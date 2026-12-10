# XCII.431 — arm the exit frame and bridge the product (T11.71.3b)

**Status. Partial, fail-closed.** The inner exit is now armed from its decoded
write set and the decoded multiply is joined to the accumulator contribution by
a kernel-checked product bridge. The body's arm order was wrong: a diagnostic
run showed the decoded conjunct order is
`[accumulator; c4; bound; word_sub; modulo]`, while the emitter applied the
reverse. Correcting the order closes three of the five named residuals — the
modulo flag, the counter word step and the `c4` channel. The sealed candidate
now leaves **two** residuals: the inner exit and the accumulator recurrence,
the latter now isolated as the `NESTED_PASS_STEP` premise set (the product-bridge
target). No `CheckedVerdict` was produced; `emitter_reproduces` stays `false`
and `hand_choices.count` stays `18`.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          35          26           0          64          89
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the frozen statement
`.bench/xcii339/x86madd/query.txt` were reused. Cargo, the emitter, the lemma
probe and the sealed kernel ran under `tools/cap.sh 8G`/`12G`. **No cap fired.**
Available memory stayed above `3 × 12G` at every start.

## 2. The exit frame (task 1)

`arith_derive::derive_exit_frame` (`src/tools/arith_derive/exit_frame.rs`)
derives the exit's register and memory write set from
`crate::tools::derive::instruction_effects` over the decoded epilogue. It is a
general decoder: the architecture only selects the effect model and an
unmodelled instruction is a named `ExitFrameRefusal::UnsupportedWrite`, never an
empty set. The store is the unique decoded read-modify-write destination
(memory destination at operand 0, register source at operand 1 — the decoder's
Intel order); the two zero-`adc` shifts immediately follow it.

For the reference `bignum_madd` object the derivation reports:

```
ROUTE_REASON reason=exit-frame written=["r13", "r14", "r15", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
```

* **written** `r13, r14, r15, rsi` — the accumulator window and the pointer the
  exit advances.
* **store** at decoded step 35 (`add r13,(rsi)`); **shifts** at 36, 37
  (`adc r14,0`, `adc r15,0`).
* **stable** is empty *as a read-set difference*: every register the exit
  mentions it also writes. The registers the transport needs stable are the
  invariant's own, so `ExitFrame::stability_facts` filters the caller's role
  registers by the derived write set. For the reference these are
  `read R10 s7 = read R10 s1`, `read R8 s7 = read R8 s1`,
  `read RBP s7 = read RBP s1`, `read RDI s7 = read RDI s1`,
  `read RDX s7 = read RDX s1` — five facts, each a decoded-write-set filter, not
  a register list. They are emitted `TRY(-guarded)` before the carrier, so a
  fact the simulation cannot supply reverts to the previous residual.

## 3. The product bridge (task 2)

`arith_derive::derive_product_bridge` selects the multiplying instruction by its
typed effect — it writes two general registers — not by a mnemonic string. For
the reference:

```
ROUTE_REASON reason=product-bridge low=RAX high=RDX operand=qword ptr [r12]
```

`NESTED_PRODUCT_BRIDGE` connects the decoded pair to the contribution as a
checked equality. The low word is the remainder and the high word the quotient
of `x*y` by the base, so the identity is `DIVISION`:

```
let NESTED_PRODUCT_BRIDGE = prove
 (`!B lo hi x y:num.
     ~(B = 0) /\ x < B /\ y < B /\ lo = (x*y) MOD B /\ hi = (x*y) DIV B
     ==> lo + B*hi = x*y`,
  ...)
```

Standalone kernel check and the sealed unit both prove it with `hyps=0`, mask
`[1;2;3]`:

```
NESTED_PRODUCT_BRIDGE hyps=0 mask=[1,2,3]
```

The lemma is emitted once in the x86 prelude (not on the ARM route), so the ARM
answer stays byte-identical.

## 4. The body conjunct order (residuals 2–4)

The XCII.429 receipt recorded the x86 arm order as
`[modulo; word_sub; bound; c4; accumulator]`, the reverse of the goal-stack
print order. A diagnostic run that wrapped each arm with a marker showed the
decoded conjunct order produced by `REPEAT CONJ_TAC` is actually
`[accumulator; c4; bound; word_sub; modulo]`:

```
===SUBGOAL=== val sum_s4 + ...                         (accumulator)
===SUBGOAL=== forall t. ... - i' ==> c4 t = 0          (c4)
===SUBGOAL=== i' <= MIN (i + 1) m - ((i + 1) - n)      (bound)
===SUBGOAL=== word_sub (word (i' + 1)) (word 1) = word i'
===SUBGOAL=== (i' + 1) MOD ... = 1 <=> i' = 0          (modulo)
===ARM1=== val sum_s4 + ...   ... ===ARM5=== (i' + 1) MOD ...
```

The arms were therefore applied to the wrong conjuncts. The x86 list is now
`[accumulator; c4; bound; word_sub; modulo]`. The `c4` channel is discharged by
the prelude's generic `C4_PREFIX_INDEX` bound (it dominates the goal's `... - i'`
threshold), so it is a decoded lemma application, not a routine fact. After the
re-emission the modulo, counter and `c4` residuals **close**; the bound was
already closing.

## 5. Emission and the sealed run

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii431/x86.cand.answer
wrote ... bytes=128676
$ sha256sum .bench/xcii431/x86.cand.answer
7d6869f497297732b081681fa7fd83d130837910262c386ced83795fddbd5349  .bench/xcii431/x86.cand.answer
```

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`.

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii431/x86.cand.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir .../.bench/xcii431/sealed1
```

The sealed transcript proves all three lemmas in the sealed unit:

```
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
NESTED_PRODUCT_BRIDGE hyps=0 mask=[1,2,3]
```

and measures:

```
===RESIDUAL===
2 subgoals (2 total)
```

The two residuals are:

1. **inner exit** — the whole `ensures x86` form `RIP = pc + 101 → pc + 124`.
   The frame/stability arming is emitted, but the pre-store frame is not yet
   rewritten into the transport's `(Wt*znew + Rg)` split, so the guarded
   `MATCH_MP_TAC NESTED_PASS_TRANSPORT` attempt still reverts.
2. **inner body accumulator** — after `MATCH_MP_TAC NESTED_PASS_STEP` the
   residual is now exactly its premise conjunction, existentially quantified
   over the product words and carries:

   ```
   `exists plo hp k1 k2 a13 a14 a15.
        B = 2 EXP 64 /\ ... /\
        a13 + B*a14 + B2*a15 = B*h0 + l0 /\
        plo + B*hp = nsum {j | j < MIN (i+1) m - ((i+1)-n) - i'} (bigdigit b ... * bigdigit a ...) /\
        a13 + plo = val sum_s4 + B*k1 /\
        a14 + hp + k1 = val sum_s5 + B*k2 /\
        a15 + k2 = val sum_s6 + B * nsum {j | ...} (\j. c4 j)`
   ```

   This is the product-to-`sum_s*` bridge made explicit: the decoded `mulq`
   pair (`RAX`/`RDX`) is the `plo`/`hp` witness, the `sum_s4/sum_s5/sum_s6`
   ghosts are the accumulator window, and `NESTED_PRODUCT_BRIDGE` is the checked
   equality that discharges the `plo + B*hp` premise once the sum is split at
   its last term.

Verdict, verbatim:

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Cap lines:

```
cap.sh: group=1310661 rc=0 sampled_group_peak_rss_kb=481064 max_process_vmhwm_kb=481064
cap.sh: group=1310260 rc=5 sampled_group_peak_rss_kb=40084 max_process_vmhwm_kb=6240
```

No `CheckedVerdict` landed, so the construction record is **not** recomputed.

## 6. Controls

The minimal-diff source reproduces both answers byte-for-byte.

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii431/x86.min.answer
wrote ... bytes=128676
7d6869f497297732b081681fa7fd83d130837910262c386ced83795fddbd5349  .bench/xcii431/x86.min.answer

$ ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii431/arm.min
wrote ... bytes=123568
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii431/arm.min
```

ARM is byte-identical to XCII.429 (`3bee1769…`, 123568 B).

Library tests (859 = 851 + the 8 new `exit_frame` tests):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 859 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1323416 rc=0 sampled_group_peak_rss_kb=2916048 max_process_vmhwm_kb=3015308
```

Kernel library (no drift):

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1317530 rc=0 sampled_group_peak_rss_kb=44108 max_process_vmhwm_kb=6204
```

The emitter was rebuilt under `tools/cap.sh 8G`; the emit run was:

```
cap.sh: group=1322884 rc=0 sampled_group_peak_rss_kb=1651096 max_process_vmhwm_kb=1823264
```

## 7. Hand choices

No `CheckedVerdict` landed, so `hand_choices` is **not** recomputed: the record
stays `emitter_reproduces: false`, `hand_choices.count: 18`. Per T11.72.7 a
count edited without a verdict is not evidence. The current 18 are the twelve
premises of `MADD_EXIT_STORE_CONSERVATION` plus the six terminal stitch facts in
`research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`;
each is still hand-supplied. The recomputation — and the derived / still-manual /
no-longer-needed marking — waits on a verdict.

## 8. What is claimed

* **Claimed:** the exit's write set and the product pair are derived from the
  decoded instruction effects (`derive_exit_frame`, `derive_product_bridge`,
  both unit-tested, no routine branch); the five stable-register facts are
  emitted via a decoded write-set filter; `NESTED_PRODUCT_BRIDGE` is proved in
  the sealed unit with `hyps=0`, mask `[1,2,3]`; the x86 body arm order is
  corrected and the modulo, counter and `c4` residuals close, reducing the
  sealed residual from five to two; the remaining two are the inner exit and
  the accumulator's `NESTED_PASS_STEP` premise set (the product-bridge target);
  ARM is byte-identical (`3bee1769…`, 123568 B); 859 library tests and the
  kernel-library check pass.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, or that the
  inner exit or accumulator is closed. The remaining obstruction is the exit's
  pre-store frame rewriting into the transport split and the sum split at the
  accumulator's last term, not the arithmetic lemmas.
