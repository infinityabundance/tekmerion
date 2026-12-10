# XCII.428 — the register-only store-frame conservation (T11.72.3b)

**Status. Partial, fail-closed.** The zero-trip **store conservation closes**. The
x86 emitted candidate now leaves **two** residuals, down from three: the inner
exit (`pc + 101 → pc + 124`) and the inner body (`pc + 76 → pc + 101`). Both are
the T11.71.3 terminal composition, not the store frame. No `CheckedVerdict`
(non-zero residual), so the construction record is unchanged
(`emitter_reproduces: false`, `hand_choices.count: 18`).

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          31          36           0          58          94
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  108G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the frozen statement
`.bench/xcii339/x86madd/query.txt` were reused. Cargo and the emitter ran under
`tools/cap.sh 8G`, the sealed capture under `tools/cap.sh 12G`. Available memory
stayed above `3 × 12G`. **No cap fired**; the sealed HOL process peaked at
`487512` kB RSS.

## 2. The derivation

The ARM zero-trip close (`MADD_ZERO_TRIP_CLOSE_TEMPLATE`) consumes the
`sum_s2`/`sum_s3`/`carry_s2`/`carry_s3` ghosts the ARM prologue leaves. The x86
`bignum_madd` produces none of these: its destination write is a
read-modify-write `add qword ptr [rsi],r13`, whose written word references the
previous memory value, followed by an `adc` carry chain, and the destination
position is carried in a separate pointer induction.

The write is selected structurally, not by a mnemonic list or a register name,
by `arith_derive::decode_x86_rmw_footprint`: exactly one base-only
read-modify-write `add [base],value` (destination a base-only memory operand,
source an accumulator register), exactly one pointer induction `add base,0x8`
after it, exactly one `inc counter` on the outer counter before it, and no other
memory write in the routine. Any other shape returns `None`; the emitted tactic
then carries the named refusal

```
(* T11.72.3b: refused: the decoded steps carry no register-only read-modify-write
   destination write (store frame unmodelled); the conservation is left observable. *)
```

The close is a **named, general kernel lemma** `STORE_FRAME_CONSERVATION`,
proved in the answer by `NUM_RING` (`hyps=0`, axiom mask `[1,2,3]`, verified in
the stamped kernel):

```
!B B2 B3 W h0 l0 Zi znew d1 d2 a13b Rghost mp ms Cc Si c:num.
   B = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
   W*(B*h0 + l0) + mp + B3*Cc = c + Si /\
   mp = W*Zi + Rghost /\
   ms = W*znew + Rghost /\
   Zi + l0 = znew + B*d1 /\
   h0 + d1 = a13b + B*d2
   ==> (W*B)*(B*d2 + a13b) + ms + B3*Cc = c + Si
```

It mentions no routine, register or state; `Cc` is the fourth-word (`c4`)
channel and `B3 = B^3`. The instantiation is fixed by the decoded store:

* `Zi = val(read memory 64 @ (ZP + 8i)) at s12` — the destination word
  **before** the store;
* `znew = val(read memory 64 @ (ZP + 8i)) at s18` — the destination word
  **after** the store;
* `d1 = bitval(B <= Zi + l0)` — the store carry;
* `a13b = val(word_add (read R14 z0) (word (bitval d1)))`, `d2 =
  bitval(B <= h0 + bitval d1)` — the two carry words the store's `adc` chain
  produces.

The two carry words are *derived* from the decoded word operations, not assumed
from ghost variables: `STORE_FRAME_CARRY` is `ACCUMULATE_ADD` at the store,
`STORE_FRAME_SHIFT_CARRY` is `ACCUMULATE_ADC_0` at the first `adc` (with the
`h0 = val(read R14 z0)` link as a premise). The pass-(i+1) sums reduce to
pass-i because the pass is empty at extent 0.

## 3. What closes

The zero-trip residual `2 EXP (64 * (i + 1)) * C' + Z(s18) + B3*Cc(i+1) =
c + Ss(i+1)` closes: the pass sums reduce to pass i, the pre-store decomposition
and the post-store frame are carried by `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`,
the two carry identities are discharged from `ACCUMULATE_ADD`/`ACCUMULATE_ADC_0`
at the decoded states, and `STORE_FRAME_CONSERVATION` is applied.

## 4. Emission

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii428/x86.answer
wrote .bench/xcii428/x86.answer ... bytes=125600
$ sha256sum .bench/xcii428/x86.answer
0c1a7c7785b2bfc7b65e778780a6c9285d21378b939650760825bbaeb4fbbebb  .bench/xcii428/x86.answer
```

The answer carries `STORE_FRAME_CONSERVATION`, `STORE_FRAME_CARRY`,
`STORE_FRAME_SHIFT_CARRY`, the two inline carry laws and
`register-only store-frame conservation`; no `@...@` template placeholder
survives.

## 5. The sealed run

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`.

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii428/x86.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii428/sealed_final
cap.sh: group=1096975 rc=0 sampled_group_peak_rss_kb=487512 max_process_vmhwm_kb=487576
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1096616 rc=5 sampled_group_peak_rss_kb=39788 max_process_vmhwm_kb=6248
```

The transcript measures:

```
===RESIDUAL===
2 subgoals (2 total)
```

The two residuals are:

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner **exit** (non-empty
   diagonal).
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner
   **body**.

The zero-trip `RIP = pc + 30 → pc + 124` goal is **gone**: its store
conservation closed. The inner exit and body are the terminal composition that
T11.71.3 names (the exit needs the non-zero pass contribution `P` of
`NESTED_CONSERVATION`, and the body is the accumulator recurrence over the
inner diagonal). Neither is the store frame; `STORE_FRAME_CONSERVATION` is the
`P = 0` form and does not close them.

## 6. Controls

ARM byte-identity (the new close is gated to `decoded_arch == "x86"` and the
`decode_x86_rmw_footprint` selection):

```
$ ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii428/arm.final
wrote ... bytes=123568
$ sha256sum .bench/xcii428/arm.final
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii428/arm.final
```

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 847 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The integration test `tools_derive::the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged`
now additionally asserts the three store-frame lemmas are inlined, the
register-only store-frame note is present, no `@...@` placeholder survives, and
the ARM answer is byte-identical (the same test pins `123568 B`, `3bee1769…`).

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive \
    --test xcii185_inner_premises --test xcii210_body --test xcii211_pointers \
    --test xcii212_wiring --test xcii213_body_conjuncts --test xcii214_body_stepper \
    --test xcii219_fail_open --test xcii253_x86_madd_decode \
    --test xcii364_x86_madd_zero_trip --test xcii424_inner_addend
(all: ok; tools_derive 33 passed)
```

Kernel library:

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 7. Hand choices

No `CheckedVerdict` was produced, so `hand_choices` is **not** recomputed. The
record stays at `emitter_reproduces: false`, `hand_choices.count: 18`. The
store-frame instantiation is now derived, and it is one of the 18 hand choices a
future verdict will retire; it is not itself a verdict, and the construction
record is left untouched.

## 8. What is claimed

* **Claimed:** the x86 register-only destination write is decoded structurally
  from the step stream (base-only read-modify-write whose written word
  references the previous memory value, pointer induction, counter increment, no
  other write); the store conservation closes from the general lemma
  `STORE_FRAME_CONSERVATION` (`hyps=0`, mask `[1,2,3]`) with the destination word
  before/after and the two `adc` carry words; the ARM answer is byte-identical
  (`123568 B`, `3bee1769…`); 847 library tests, the listed integration tests and
  the kernel library check pass; an unmodelled shape is a named refusal.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, or that the
  inner exit or inner body is closed. The measured residuals are the two
  `ensures` goals above.
