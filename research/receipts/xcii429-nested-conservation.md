# XCII.429 — the non-zero pass contribution (T11.71.3)

**Status. Partial, fail-closed.** The register-only pass composition is now a
general, kernel-proved lemma pair derived from the decoded chain, and the x86
inner body is decomposed into named residuals instead of reverting whole. The
sealed candidate still produces **no** `CheckedVerdict`: it leaves **five**
named residuals (the inner exit plus four inner-body conjuncts). The
construction record is unchanged (`emitter_reproduces: false`,
`hand_choices.count: 18`), because no verdict landed.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          34           0          59          92
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the frozen statement
`.bench/xcii339/x86madd/query.txt` were reused. Cargo, the emitter and the
standalone lemma check ran under `tools/cap.sh 8G`/`12G`; the sealed kernel under
`tools/cap.sh 12G`. **No cap fired.** Available memory stayed above `3 × 12G`.

## 2. The two lemmas

Both are routine-free (no register, no state, no `madd`) and are proved by
`NUM_RING` (`hyps=0`, axiom mask `[1,2,3]`). The variable names avoid the x86
prelude's lowercase gpr constants (`r13`, `r14`, `r15` are `gpr` definitions in
`x25_prelude_x86`, so `a13`/`a14`/`a15` are used); this was the first sealed
compile failure (`B cannot have type num and gpr simultaneously`), fixed by the
rename.

`NESTED_PASS_TRANSPORT` — the `NESTED_CONSERVATION`-class transport for a
register-only pass with **non-zero** contribution `Pc`:

```
!Radix Radix2 Radix3 Wt Cin Zi znew d1 d2 a13 a14 a15 a13b a14b Pc Cc Rg Si Ctot:num.
   Radix = 2 EXP 64 /\ Radix2 = Radix*Radix /\ Radix3 = Radix2*Radix /\
   Wt*Cin + (Wt*Zi + Rg) + Radix3*Cc = Ctot + Si /\
   a13 + Radix*a14 + Radix2*a15 = Cin + Pc /\
   Zi + a13 = znew + Radix*d1 /\
   a14 + d1 = a13b + Radix*d2 /\
   a15 + d2 = a14b
   ==> (Wt*Radix)*(Radix*a14b + a13b) + (Wt*znew + Rg) + Radix3*Cc =
       Ctot + (Si + Wt*Pc)
```

This is the pre-store accumulator (`a13 + B*a14 + B²*a15 = Cin + Pc`), the RMW
store carry (`Zi + a13 = znew + B*d1`), the two `adc` shifts
(`a14 + d1 = a13b + B*d2`, `a15 + d2 = a14b`) and the pass-i conservation,
concluding the pass-(i+1) transport. The proved `STORE_FRAME_CONSERVATION` is
exactly its `Pc = 0` form; the ARM template's `sum_s2`/`sum_s3`/`carry_s2`/
`carry_s3` are not consumed.

`NESTED_PASS_STEP` — the per-iteration recurrence (the inner body), one product
`plo + B*hp = prod` added to the three-word window with its two carries; the top
carry `k3` is the `c4` channel:

```
!Radix Radix2 Radix3 Cin Pc prod plo hp k1 k2 k3 a13 a14 a15 a13b a14b a15b:num.
   Radix = 2 EXP 64 /\ Radix2 = Radix*Radix /\ Radix3 = Radix2*Radix /\
   a13 + Radix*a14 + Radix2*a15 = Cin + Pc /\
   plo + Radix*hp = prod /\
   a13 + plo = a13b + Radix*k1 /\
   a14 + hp + k1 = a14b + Radix*k2 /\
   a15 + k2 = a15b + Radix*k3
   ==> a13b + Radix*a14b + Radix2*a15b + Radix3*k3 = Cin + (Pc + prod)
```

Standalone kernel check (`.bench/xcii429/pass_lemmas2.ml`):

```
$ tools/cap.sh --timeout 600 12G -- bash -c "cat .bench/xcii429/pass_lemmas2.ml | .bench/hol-light-stamp3/hol.sh"
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
===PASS_LEMMAS_OK===
cap.sh: group=112... rc=0
```

The same two report lines appear in the sealed transcript (section 5), so the
sealed run itself proves them.

## 3. The derivation (decoded loop-carried facts)

`arith_derive::derive_pass_transport` (`src/tools/arith_derive/pass_conservation.rs`)
reads the decoded step stream and returns a typed `PassTransport`. It is selected
structurally, never by a mnemonic list or a register spelling:

* the unique read-modify-write destination store (`add [base],value`, memory
  destination at operand 0, register source at operand 1 — the decoder's Intel
  order) in the epilogue;
* the two `adc reg,0` shifts that immediately follow it (the two register words
  that become the next pass's low and middle carry);
* the three-word accumulator window the store value belongs to (the store value
  is the low word, the two shifts the middle and high);
* the multiplying instruction in the inner body (`mul`/`imul`, two output
  words);
* the inner counter (the register the inner body `dec`s).

A missing piece is a named `PassRefusal` (`NoAccumulatorWindow`, `NoStore`,
`NoShiftCarries`, `NoProduct`, `NoCounter`); the ARM shape is refused by the
register-only gate. The emitter route line for the reference object:

```
ROUTE_REASON reason=pass-transport accumulator=["R13", "R14", "R15"] store_value=R13 shift_words=["R14", "R15"] product=["RAX", "RDX"] counter=RBX
```

The lemmas are emitted once in the x86 prelude and consumed: the exit carrier is
prefixed with `TRY (MATCH_MP_TAC NESTED_PASS_TRANSPORT)` and the body
accumulator with `TRY (MATCH_MP_TAC NESTED_PASS_STEP)`; a non-matching goal
reverts to the previous observable residual.

## 4. Emission

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii429/x86.final.answer
wrote ... bytes=127312
$ sha256sum .bench/xcii429/x86.final.answer
32e074de7c5b668da54691ec4b21baebf0035b3f0de3d891a0507bb467831f88  .bench/xcii429/x86.final.answer
```

The body tactic's x86 arm order is corrected. The decoded inner invariant leaves,
after rewriting, the modulo flag, the counter word step, the progress bound, the
`c4` channel and the accumulator — in that order. The ARM template's order
(accumulator first, a pointer conjunct) raised `THENL: wrong number of
subgoals` and reverted the whole body. The x86 arms are now
`[modulo; word_sub; bound; c4; accumulator]`, each `TRY`-guarded so a failure
narrows the residual instead of reverting it. The progress bound closes.

## 5. The sealed run

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`, answer
`32e074de7c5b668da54691ec4b21baebf0035b3f0de3d891a0507bb467831f88`.

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii429/x86.final.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir .../.bench/xcii429/final2_sealed
cap.sh: group=1213206 rc=0 sampled_group_peak_rss_kb=499604 max_process_vmhwm_kb=499604
cap.sh: group=1212812 rc=5 sampled_group_peak_rss_kb=39944 max_process_vmhwm_kb=6280
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The transcript proves the two lemmas in the sealed unit:

```
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
```

and measures:

```
===RESIDUAL===
5 subgoals (5 total)
```

The five residuals are:

1. inner **exit** `ensures x86` `RIP = pc + 101 → pc + 124` — the store
   transition. The transport lemma is tried; its goal is still the whole
   `nfold` frame form, not the lemma's `(Wt*znew + Rg)` split, so the guarded
   attempt reverts and the conservation stays observable.
2. inner **body** `(i' + 1) MOD 2 EXP 64 = 1 <=> i' = 0` — the modulo flag.
3. inner **body** `word_sub (word (i' + 1)) (word 1) = word i'` — the counter
   step.
4. inner **body** `forall t. t < MIN (i + 1) m - ((i + 1) - n) - i' ==> c4 t = 0`
   — the `c4` channel over the one extra iteration.
5. inner **body** the accumulator recurrence in `sum_s4`/`sum_s5`/`sum_s6` form
   — the RHS of `NESTED_PASS_STEP`; the `ACCUMULATE_*` ghosts are present but the
   product/`NESTED_PASS_STEP` bridge is not yet discharged.

The progress bound (`i' <= MIN (i + 1) m - ((i + 1) - n)`) **closed**. The body
is no longer one opaque residual; it is five named ones. This is a decomposition,
not a closure (T11.72.6): more subgoals, strictly less work each.

## 6. Controls

ARM byte-identity (the new lemmas, route and body arms are gated to
`decoded_arch == "x86"`):

```
$ ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii429/arm.final
wrote ... bytes=123568
$ sha256sum .bench/xcii429/arm.final
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii429/arm.final
```

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 851 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Kernel library:

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1226601 rc=0 sampled_group_peak_rss_kb=44344 max_process_vmhwm_kb=6172
```

## 7. Hand choices

No `CheckedVerdict` was produced, so `hand_choices` is **not** recomputed. The
record stays at `emitter_reproduces: false`, `hand_choices.count: 18` (T11.72.7
is unchanged: a count edited without a verdict is not evidence).

## 8. What is claimed

* **Claimed:** the general non-zero pass transport and the per-iteration
  recurrence are proved in the kernel from the decoded chain (`hyps=0`, mask
  `[1,2,3]`), emitted once on the x86 route and consumed by guarded exit/body
  attempts; the decoded facts that select them are `accumulator=[R13,R14,R15]`,
  `store_value=R13`, `shift_words=[R14,R15]`, `product=[RAX,RDX]`,
  `counter=RBX`; the x86 body arm order is corrected and the progress bound
  closes; ARM is byte-identical (`3bee1769…`, 123568 B); 851 library tests and
  the kernel-library check pass.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, or that the
  inner exit or inner body is closed. The measured residuals are the five
  `ensures`/conjunct goals above. The remaining obstruction is the x86
  frame/stability arming of the exit (the pre-store frame is not yet rewritten
  into the transport's `Wt*znew + Rg` split) and the product-to-`sum_s*` bridge
  for the body, not the arithmetic lemmas.
