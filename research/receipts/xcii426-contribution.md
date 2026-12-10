# XCII.426 — contribution provenance for the inner accumulator addend

**Status.** **Positive for the classifier, fail-closed for the candidate.** The
inner accumulator classifier no longer asks the binary question "did a memory
operand reach an accumulator". It derives a typed contribution for each decoded
step: where the contribution comes from (which frame pointer the memory operand
addresses), what it does (introduce, accumulate, transfer, replace, emit), and
which decoded facts it depends on. The five example forms named in T11.72.8
classify distinctly, and an out-of-range instruction index is a named refusal.
Both current implementations classify exactly as before: the ARM answer is
byte-identical and the x86 candidate is unchanged, so its sealed residual is
still **four subgoals** and the capture is still `MissingVerdict`.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37           1           0          84          88
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

One HOL process at a time. The build and the tests ran under `tools/cap.sh 8G`;
the sealed run under `tools/cap.sh 12G` (via `tools/sealed_capture.sh --cap 12G`).
No cap fired. The build peak was `max_process_vmhwm_kb=1807828`; the sealed
launch peak was `sampled_group_peak_rss_kb=394720 max_process_vmhwm_kb=394720`.
The stamped kernel `.bench/hol-light-stamp3`, the `.bench/xcii34/gen` x86
library and the frozen statement `.bench/xcii339/x86madd/query.txt` were reused.

## 2. The contribution model

`src/tools/arith_derive/inner_addend.rs` now defines:

```rust
pub struct Contribution {
    pub origin: ValueOrigin,       // DestinationFrame | SourceFrame | Accumulator | Immediate
    pub weight: RadixWeight,       // (2^limb_bits)^exponent
    pub state: StateId,
    pub phase: PhaseId,
    pub dependencies: Vec<FactId>,
}

pub enum ContributionEffect {
    Introduce,   // pure load defines an accumulator from a frame limb
    Accumulate,  // add/sub form accumulates into an accumulator
    Transfer,    // register-to-register move defines an accumulator
    Replace,     // store overwrites a frame limb
    Emit,        // read-modify-write emits the accumulator into a frame limb
}
```

A step yields `Option<StepContribution>` (`effect` plus `contribution`). The
classifier constructs the contribution with the limb weight `RadixWeight::limb(0)`
(the enclosing pass summation supplies the outer weight), the phase/state of the
range being scanned, and the decoded instruction index as the dependency fact
(`FactId(step.index)`). `MemoryFrames` carries the destination frame pointer and
the source-frame pointers, and `MemoryFrames::from_roles` reads them from the
decoded role map (the array role with a captured original value is the
destination; the read-only roles with a preserved source value are the sources).

The effect-to-shape mapping used by `derive_inner_addend` is:

| effect | origin | shape contribution |
|---|---|---|
| `Introduce` / `Accumulate` | `DestinationFrame` | the destination limb enters the accumulator (`LoadsDestination`) |
| `Emit` | `DestinationFrame` | the accumulator is added into the destination limb at the store (`StoresAtEnd`) |
| `Replace` | `DestinationFrame` | an overwrite; the previous destination limb does not survive |
| `Introduce` / `Accumulate` | `SourceFrame` | a source operand, not the destination limb |
| `Transfer` / `Accumulate` | `Accumulator` / `Immediate` | register-only accumulation |

## 3. The classification rule and the decoded fact it uses

For each step in the decoded prologue, inner body and epilogue ranges:

1. **Origin** is read from the memory operand's base register
   (`memory_base`): `[rsi]`, `qword ptr [rsi + 8]`, `[rsi + rcx*8]`,
   `[x1, x9, lsl #3]` and `(%rsi,%rcx,8)` all name their first register-like
   token. The base is compared against `MemoryFrames`: the destination frame
   pointer gives `DestinationFrame`, a source-frame pointer gives `SourceFrame`,
   and an unattributed address gives no contribution (the step cannot be placed).
2. **Effect** is read from the decoded instruction's value expression:
   * a destination that is an accumulator register and a pure load/move
     (`ldr`/`mov`/`movzx`/…) is `Introduce`; an add/sub form is `Accumulate`;
   * a register-to-register move into an accumulator is `Transfer`;
   * a memory write whose value expression is `dest := dest OP src` (the
     accumulating ALU forms: `add`, `adc`, `sub`, `sbb`, `and`, `or`, `xor`,
     `inc`, `dec`, `not`, shifts, …) references the previous memory value and is
     `Emit`; a move/store whose expression is `dest := src` is `Replace`.

The read-modify-write/overwrite split is therefore the decoded write's value
expression, not the mnemonic's shape class. The five example forms resolve as:

| step | origin | effect |
|---|---|---|
| `add r13, qword ptr [rsi]` | `DestinationFrame` | `Accumulate` |
| `add r13, qword ptr [rcx]` | `SourceFrame` | `Accumulate` |
| `mov r13, qword ptr [rsi]` | `DestinationFrame` | `Introduce` |
| `add qword ptr [rsi], r13` | `DestinationFrame` | `Emit` |
| `mov qword ptr [rsi], r13` | `DestinationFrame` | `Replace` |

The implementation and integration tests pin these five classifications
(including that the first three and the last two pairs differ), and pin that a
destination-frame `Replace` (`mov [rsi],r13`) is **not** a `StoresAtEnd` shape.

A declared step index that is zero or beyond the decoded stream now returns
`InnerAddendRefusal::InstructionIndexOutOfRange { index, len }` instead of being
silently skipped. `UnknownSemantics` (an unmodelled mnemonic) and
`UnrecognizedShape` are still named refusals.

## 4. Decoded evidence

The emitter prints the classification as a route reason. On the committed
objects (the x86 stream drops `ENDBR64`):

```
x86: ROUTE_REASON reason=inner-addend shape=StoresAtEnd
x86: ROUTE_REASON reason=inner-addend shape=StoresAtEnd
arm: ROUTE_REASON reason=inner-addend shape=LoadsDestination
arm: ROUTE_REASON reason=inner-addend shape=LoadsDestination
```

* **x86** — the destination frame is `rsi`. No instruction loads an accumulator
  (`r13`/`r14`/`r15`) from memory; the inner loop accumulates only into those
  registers (`add r13,rax; adc r14,rdx; adc r15,0`). The destination write at
  trimmed `0x67` is the read-modify-write `add qword ptr [rsi], r13`, whose value
  expression references the previous destination limb: `Emit`, the
  `StoresAtEnd` shape.
* **ARM** — the destination frame is `x1`. The prologue carries
  `ldr x8, [x1, x9, lsl #3]` (a pure load into accumulator `x8`), so the
  destination limb enters the accumulator: `LoadsDestination`. The later
  `str x6, [x1, x9, lsl #3]` is an overwrite (`Replace`) and does not decide the
  shape.

## 5. Emission digests

```
$ target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii426/x86.answer
wrote .bench/xcii426/x86.answer ... bytes=109078
$ sha256sum .bench/xcii426/x86.answer
8a628acc42a13e3d427175c61c40e66cb6ef6fcff0f97ff54ba3938524d448c7

$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii426/arm.answer
wrote .bench/xcii426/arm.answer ... bytes=123568
$ sha256sum .bench/xcii426/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
```

Both are unchanged from XCII.425: `x86` `8a628acc…` (109078 B), `arm`
`3bee1769…` (123568 B). The refactor changes the classifier, not the emitted
candidate.

## 6. The sealed residual

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`, answer
`.bench/xcii426/x86.answer` (sha256 `8a628acc…`).

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii426/x86.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii426/sealed
cap.sh: group=754930 rc=0 sampled_group_peak_rss_kb=394720 max_process_vmhwm_kb=394720
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

and in the transcript:

```
===RESIDUAL===
4 subgoals (4 total)
```

The four residuals are the same as XCII.424/XCII.425: the inner exit, the inner
body, the zero-trip invariant residue and the zero-trip store conservation. No
new obligation was added or discharged by this refactor.

## 7. Tests

Library unit tests (the nine new `inner_addend` tests plus the seven existing
ones):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 846 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The new tests are `adding_the_destination_limb_accumulates_from_the_destination_frame`,
`adding_a_source_operand_accumulates_from_the_source_frame`,
`moving_from_the_destination_introduces_rather_than_accumulates`,
`a_read_modify_write_store_emits_the_accumulator`,
`an_overwriting_store_replaces_the_limb`,
`the_five_forms_have_distinct_classifications`,
`an_out_of_range_instruction_index_is_refused_by_name`,
`an_overwriting_store_is_not_a_stores_at_end_shape`, and
`a_source_operand_load_does_not_count_as_the_destination`.

Integration tests (the madd suite, including the committed-object scan that fixes
both implementations):

```
$ tools/cap.sh 8G -- cargo test --offline \
    --test xcii185_inner_premises --test xcii210_body --test xcii211_pointers \
    --test xcii212_wiring --test xcii213_body_conjuncts --test xcii214_body_stepper \
    --test xcii219_fail_open --test xcii253_x86_madd_decode \
    --test xcii364_x86_madd_zero_trip --test xcii424_inner_addend
(all: ok; 35 tests)
```

`xcii424_inner_addend` now supplies the decoded frames (`rsi`/`rcx`/`r9` for
x86, `x1`/`x3`/`x5` for ARM) and asserts `StoresAtEnd` for the x86 object and
`LoadsDestination` for the ARM object.

Kernel library:

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 8. What is claimed

* **Claimed:** the inner accumulator classifier produces a typed `Contribution`
  and `ContributionEffect`; the origin is the memory operand's base against the
  destination/source frame pointers; the read-modify-write/overwrite split is
  the decoded write value expression; the five T11.72.8 forms classify
  distinctly; an out-of-range instruction index is a named refusal. The ARM
  answer is byte-identical (`3bee1769…`, 123568 B), the x86 candidate is
  unchanged (`8a628acc…`, 109078 B), and 846 library tests, the madd integration
  suite and the kernel library check pass.
* **Not claimed:** a `CheckedVerdict` for the x86 candidate, `emitter_reproduces:
  true`, or that the four residuals are closed. The sealed run measured in
  section 6 is the exact failure state.
