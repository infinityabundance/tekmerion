# XCII.424 — the inner accumulator addend from the decoded code shape

**Status.** **Partial, fail-closed.** The inner accumulator's destination addend
is now derived from the decoded code shape instead of an ISA-shaped assumption,
and the x86 inner invariant no longer carries the ARM-only
`val (read (memory, z + 8i))` term. The emitted x86 candidate still fails closed
with **four residuals**: the inner body and exit (phase composition) and the two
zero-trip parts (the invariant residue at `i+1` and the store conservation). The
construction record is unchanged (`emitter_reproduces: false`,
`hand_choices.count: 18`); no verdict exists.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30           5           0          87          94
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  108G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the frozen statement
`.bench/xcii339/x86madd/query.txt` were reused. The sealed run was capped at
`12G`, the build and the tests at `8G`; no cap fired. The sealed launch peak was
`sampled_group_peak_rss_kb=405252 max_process_vmhwm_kb=405252`; the build peak
was `max_process_vmhwm_kb=2288724`.

## 2. The shape rule (`arith_derive::derive_inner_addend`)

`src/tools/arith_derive/inner_addend.rs` classifies the per-pass destination-limb
placement from the decoded instruction effects, never from an architecture name.
For every step in the decoded prologue, inner body and epilogue ranges:

* a step **loads the destination into the accumulator** when its modelled write
  set (`derive::instruction_effects`) contains an accumulator register and one of
  its operand spellings is a memory operand (`lea` is excluded: it names memory
  but computes an address and reads no data);
* a step **stores the accumulator** when it writes memory and one of its
  non-memory value operands names an accumulator register.

The classification is:

| decoded shape | `InnerAccumulatorAddend` |
|---|---|
| any load into an accumulator (even if the loop also stores at the end) | `LoadsDestination` |
| accumulates only into registers, stores the accumulator at the end | `StoresAtEnd` |
| neither | `Err(UnrecognizedShape)` |

The refusals are named: `NoAccumulator` (no register set supplied),
`UnknownSemantics` (an unmodelled instruction, so the write set is unknown) and
`UnrecognizedShape` (neither access decoded). Nothing defaults to an ISA guess.

## 3. The decoded evidence

The emitter prints the classification as a route reason. On the committed
objects (trimmed stream; x86 drops `ENDBR64`):

```
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=inner-addend shape=LoadsDestination
```

(the x86 route prints `StoresAtEnd` twice — once for the invariant, once for the
body template; the ARM route prints `LoadsDestination` twice).

* **x86** — no instruction loads an accumulator (`r13`/`r14`/`r15`) from memory.
  The inner loop accumulates only into the three registers (`add r13,rax; adc
  r14,rdx; adc r15,0`) and the destination write at trimmed `0x67` is the
  read-modify-write `add qword ptr [rsi], r13` — a store of the low accumulator.
* **ARM** — the prologue loads the destination limb into the accumulator with
  `ldr x8, [x1, x9, lsl #3]`, then `adds`/`adcs`/`adc` add it with carry.

`tests/xcii424_inner_addend.rs` pins both classifications on the committed
objects (it skips when the s2n-bignum tree is absent) and asserts the decoded
evidence: the x86 base-only RMW store names `r13`, and the ARM `ldr` targets
`x8`.

## 4. What was applied

* `positional.rs`: `inner_recursion_lowered_with_addend`,
  `inner_summary_lowered_with` and `inner_entry_accumulator_with` carry the typed
  placement. For `StoresAtEnd` the destination limb is omitted from the inner
  entry accumulator (the limb is added at the store, not in the pass). The old
  entry points delegate with `LoadsDestination`, so no existing fixture changes.
* `emit.rs`: the placement is derived once in `assemble_madd_candidate` (for the
  inner invariant) and once in the inner close (for the body template). For
  `StoresAtEnd` the body template drops the destination read from the pre-state
  equation and from both `final_arith` occurrences, and the right-side bound's
  `ARITH_RULE` is relaxed from a four-term to a three-term premise. The upper
  bound may still name the destination limb; only the equation and the
  decomposition drop it. The ARM path (`LoadsDestination`) is byte-identical.

The emitted candidates:

```
x86: 108676 B  sha256 cc65129b3e77114e6b24493f51e338a0c5b419c7f532cc9b4d2f435fe8ca509d
arm: 123568 B  sha256 3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
```

The ARM answer is unchanged from XCII.423 (`3bee1769…`).

## 5. The sealed run

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii424/emitted.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii424/sealed
cap.sh: group=599165 rc=0 sampled_group_peak_rss_kb=405252 max_process_vmhwm_kb=405252
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

and in the transcript:

```
===RESIDUAL===
4 subgoals (4 total)
```

The four residuals, measured (`verdict.transcript`):

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner **exit** (non-empty
   diagonal).
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner **body**.
3. entry `z0` at `pc + 30`, under `MIN (i + 1) m - ((i + 1) - n) = 0` — the
   **zero-trip invariant residue**, six conjuncts:

   ```
   word_add (word i) (word 1) = word (i + 1) /\
   l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) = 2 EXP 64 * h0 + l0 /\
   (forall t. t < 0 ==> c4 t = 0) /\
   h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\
   word_sub (if … then … else …) (if … then … else …) =
     word (MIN (i + 1) m - ((i + 1) - n))
   ```

4. entry `z0` — the **zero-trip store conservation**: the pointer successor
   `word_add (word_add (word z) (word (8 * i))) (word 8) =
   word_add (word z) (word (8 * (i + 1)))` and the `CONSERV_ZERO` equation
   through the store.

The derivation's visible effect is in residual 3: its accumulator conjunct is now
`l0 + B*h0 + B²*val (word 0) = B*h0 + l0`, i.e. the correct x86 equation. The
ARM-shaped `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s14)`
term is gone. (The obligation that the finding called "inner-initial", `pc + 30 →
pc + 76` under the non-zero extent, is not among the residuals; the residual at
`pc + 30` is the zero-trip branch, keyed by `z0` and `MIN … = 0`.)

## 6. Why the four remain

* **Residuals 1 and 2 (body, exit)** need the certified phase composition of
  T11.71.3: composing `I ∧ T₁ ⇒ J` and `J ∧ T₂ ⇒ K` with the memory frame, the
  conservation and the state identities. The emitter has no composition engine
  for that transport, and no tactic tail was added.
* **Residuals 3 and 4 (zero-trip)** are not addend-determined either. The
  emitter's zero-trip close (`zero_trip_conservation_close`) is gated on
  `decoded_pair_carry_gate` — the ARM `adds`/`adcs`/plain-`adc` carry chain — and
  consumes the ARM carry ghosts (`sum_s2`, `carry_s2`, …). The x86 register-only
  shape has no such ghosts, so the close is not emitted and the residue stays
  observable. The pointer-successor conjunct additionally needs its own word
  proof (the emitted `zero_word_step` proves the counter identity
  `word_add (word i) (word 1) = word (i + 1)`, not the pointer one), and
  `CONSERV_ZERO` needs the x86 store-frame instantiation. This is the same
  composition work named T11.71.3, not the addend.

## 7. Controls

ARM byte-identity (the addend derivation classifies the ARM prologue as
`LoadsDestination`, so its template is unchanged):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii424/arm.answer
$ wc -c .bench/xcii424/arm.answer
123568 .bench/xcii424/arm.answer
$ sha256sum .bench/xcii424/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii424/arm.answer
```

Library tests (819 before this change; seven shape-derivation tests added):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 826 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The seven new unit tests are `a_load_into_the_accumulator_carries_a_memory_addend`,
`a_store_of_the_accumulator_at_the_end_has_no_addend`,
`a_loop_with_neither_access_is_refused_by_name`,
`no_accumulator_is_refused_by_name`,
`an_unmodelled_instruction_is_refused_by_name`,
`a_lea_naming_memory_is_not_a_load_into_the_accumulator`, and
`a_load_that_still_stores_at_the_end_is_loads_destination`.

Integration tests:

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii424_inner_addend
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo test --offline \
    --test xcii185_inner_premises --test xcii210_body --test xcii211_pointers \
    --test xcii212_wiring --test xcii213_body_conjuncts --test xcii214_body_stepper \
    --test xcii219_fail_open --test xcii253_x86_madd_decode --test xcii364_x86_madd_zero_trip
(all: ok)
```

Kernel library:

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 8. The construction record

No `CheckedVerdict` was produced, so the record is left at
`emitter_reproduces: false`, `hand_choices.count: 18`. No hand choice is
retired: the addend is now derived, but the candidate does not close and the
terminal arithmetic is still supplied by the harness. The record file is
unchanged.

## 9. What is claimed

* **Claimed:** the inner accumulator's destination addend is derived from the
  decoded code shape (`derive_inner_addend`), with a named refusal for an
  unrecognised shape; the x86 inner invariant no longer carries the ARM-only
  destination read, and the body template's equation/decomposition drop it; the
  ARM answer is byte-identical (`123568 B`, `3bee1769…`); the sealed candidate
  fails closed with the four residuals above, whose accumulator conjunct is now
  the correct x86 equation; 826 library tests, the listed integration tests and
  the kernel library check pass.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate,
  `emitter_reproduces: true`, or that any of the four obligations is closed. The
  body/exit and the zero-trip close are the phase-composition work of T11.71.3.
