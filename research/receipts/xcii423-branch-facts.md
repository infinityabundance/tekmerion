# XCII.423 — the decoded branch facts, general per conditional branch

**Status.** **Partial, fail-closed.** The missing piece named in T11.71.1 —
the flag condition and the operands of every decoded `cmp`/`test` + `jcc`
pair — is now derived from the decoded stream, per branch, with a typed
relation and a named refusal for every pair the decoder does not understand.
The emitted x86 candidate is **byte-identical** to XCII.422 and still fails
closed with **four residuals**. The residuals are not branch-determined: the
inner-initial accumulator conjunct needs the phase composition of T11.71.3,
and the zero-trip conjuncts are a pointer word identity and the conservation
through the store. The construction record is unchanged
(`emitter_reproduces: false`, `hand_choices.count: 18`).

The four facts are now reported for the `bignum_madd` stream, including the two
branches outside the inner guard:

```
ROUTE_REASON reason=branch-fact position=9 branch_address=0x13 condition=Zero flags=[Zf] producer_address=0x10 operands=["rdi", "rdi"] predicate=Some(Equal)
ROUTE_REASON reason=branch-fact position=24 branch_address=0x41 condition=BelowOrEqual flags=[Cf, Zf] producer_address=0x3e operands=["rbx", "rax"] predicate=Some(UnsignedLessEqual)
ROUTE_REASON reason=branch-fact position=34 branch_address=0x65 condition=NotZero flags=[Zf] producer_address=0x62 operands=["rbx"] predicate=Some(NotEqual)
ROUTE_REASON reason=branch-fact position=42 branch_address=0x7f condition=Below flags=[Cf] producer_address=0x7c operands=["r10", "rdi"] predicate=Some(UnsignedLess)
```

Nothing in the schema names a routine, a register list, a task id or a step
count; the operands are the decoded operands, and the producer is found by
scanning backward to the nearest instruction whose modelled flag writes reach
the branch.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          29           6           0          88          95
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  108G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the `.bench/xcii339/x86madd/query.txt`
statement were reused. The sealed run was capped at `12G` and the
builds/tests at `8G`; no cap fired. The launch peak was
`sampled_group_peak_rss_kb=407360 max_process_vmhwm_kb=407360`.

## 2. The fact schema (`src/tools/arith_derive/branch.rs`)

`derive_branch_fact(steps, branch)` decodes one conditional branch:

* `condition` — `ConditionCode::from_mnemonic` (the branch's own decoded
  condition; `NotConditional` otherwise);
* `flags_read` — `condition.reads()`;
* `producer` — the nearest preceding instruction whose `x86_flag_model` writes
  at least one read flag, with its decoded index, address, mnemonic and
  operands;
* `reaching` — one `FlagDefinition` per read flag, naming the producer;
* `predicate` — the architecture-neutral `BranchPredicate`, when the condition
  is one of the six relation forms.

The scan refuses by name:

| situation | refusal |
|---|---|
| the nearest flag writer does not write every read flag (`inc` before `jbe`) | `FlagsNotProduced` |
| the nearest writer leaves a read flag architecturally undefined (`mul` before `jbe`) | `UndefinedComparison` |
| an unmodelled instruction lies between the branch and a writer | `UnknownFlagModel` |
| no preceding instruction writes the read flags | `NoReachingProducer` |

`derive_branch_facts(steps)` runs this over every x86 conditional branch in the
stream and returns one `BranchFactOutcome` per branch (`Ok` fact or `Err`
refusal); non-conditional steps are not subjects. The emitter prints the
outcome as `ROUTE_REASON reason=branch-fact …` or
`ROUTE_REASON reason=branch-fact-refused …`.

The four decoded pairs behind the report above are (object addresses; the
decoded stream trims `ENDBR64`):

```
0x10  test rdi,rdi        je  +0x6f   (zero-length guard: ZF)
0x3e  sub  rbx,rax        jbe +0x24   (inner guard: CF ∨ ZF)
0x62  dec  rbx            jne -0x25   (inner back edge: ZF)
0x7c  cmp  r10,rdi        jb  -0x64   (outer back edge: CF)
```

## 3. The typed predicate (T11.71.2)

`BranchPredicate` is
`{ UnsignedLess, UnsignedLessEqual, UnsignedGreater, UnsignedGreaterEqual,
Equal, NotEqual }`. `from_condition` maps the six x86 relation conditions;
signed, parity and overflow conditions yield `None` and are refused.
`from_arm_mnemonic` maps the six AArch64 forms. The correspondence is rendered
by the decoded vocabulary:

```
x86 `jbe`  -> UnsignedLessEqual -> "(read CF s \/ read ZF s)"
ARM `b.ls` -> UnsignedLessEqual -> "(~read C s \/ read Z s)"
```

A test pins that the two certificates name the same relation. The x86
inner-initial not-taken and zero-trip taken constructors now gate on
`BranchPredicate::UnsignedLessEqual` derived from `compare_frame`, instead of a
hard-coded `ConditionCode::BelowOrEqual`; a decoded pair that is any other
relation is refused by name.

The emitted text is unchanged for the `madd` guard because the decoded pair is
the same `sub`/`jbe` pair; the change is the general derivation and the typed
relation, not a different proof tail.

## 4. The sealed run

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii423/emitted.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii423/sealed
cap.sh: group=558992 rc=0 sampled_group_peak_rss_kb=407360 max_process_vmhwm_kb=407360
adjudicator=…/target/debug/adjudicate sha256=b6f11d35…
answer=.bench/xcii423/emitted.tactic sha256=7eb398a3ce8ecf05f1b4301b35e126158aa89eaf8985d0d58e5d6dfe2e6ff65e
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

and in the transcript:

```
===RESIDUAL===
4 subgoals (4 total)
```

The emitted x86 candidate is 108838 B, sha256 `7eb398a3…`, the same bytes as
XCII.422. The expected statement digest is unchanged, so the refusal is the open
residual, not a wrong conclusion.

## 5. The four residuals, and what is missing (T11.71.3)

In residual order, all four carry the decoded frame and the branch decisions
(uniformly: the taken/not-taken flag relations are established, and control
reaches the named state).

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner **exit**. The arm
   reverts whole; the store isolation attaches, the simulation/conservation tail
   does not. Not branch-determined.
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner
   **body**. The `dec rbx; jne` back edge is decided by the loop rule; the arm
   reverts on the accumulator preservation. Not branch-determined.
3. `ensures x86` `RIP = pc + 30 → pc + 76` — the inner **initial**; the branch
   resolves and the arm runs to `s14` (`RIP = pc + 76`). The remaining goal is
   six conjuncts; the branch/flag part is discharged and what remains is:

   ```
   word_add (word i) (word 1) = word (i + 1) /\
   l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) =
     2 EXP 64 * h0 + l0 +
     val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s14) /\
   (forall t. t < 0 ==> c4 t = 0) /\
   h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\
   word_sub (if … then … else …) (if … then … else …) =
     word (MIN (i + 1) m - ((i + 1) - n))
   ```

   The exact missing piece is a **phase composition**, not a branch fact. The
   inner invariant's accumulator relation (the `ENSURES_WHILE_PADOWN_TAC`
   template) is

   ```
   val R13 + B*val R14 + B^2*val R15 + B^3*sum c4
     = B*h0 + l0 + val(read(memory at z+8*i)) + sum bigdigits
   ```

   At the initial obligation `p1 = MIN(i+1)m - ((i+1)-n)`, so the sums are
   empty; the decoded prologue leaves `R13 = l0`, `R14 = h0`, `R15 = 0`
   (`xor r15,r15` at `0x22`; the carried words are the outer head's). The
   conjunct therefore reduces to `l0 + B*h0 = B*h0 + l0 + val(mem at z+8*i)`,
   which holds only if that limb is zero. It is false in general. The
   destination limb is **not** accumulated inside the x86 inner loop: `0x50`
   loads the operand and accumulates into `R13/R14/R15`; the destination limb
   is written only at `0x6b` (`add [rsi],r13; adc r14; adc r15`). The
   `val(read(memory at z+8*i))` term belongs to the ARM code shape, whose
   prologue accumulates the destination limb. The x86 inner invariant must drop
   that term and the store/outer-transition must be re-derived against it;
   that is the certified phase composition T11.71.3. The last conjunct
   (`word_sub lower upper = word (MIN …)`) is the `RBX` component; it is the
   decoded `sub`'s destination value, a `cmovb` word identity, not the flag
   condition the branch supplies.
4. `ensures x86` `RIP = pc + 30 → pc + 124` under
   `MIN (i + 1) m - ((i + 1) - n) = 0` — the inner **zero-trip**. The taken
   branch decision attaches (`test`/`sub` flag reads are consumed) and the arm
   reaches the epilogue store. The remaining goal at `s18` is two conjuncts:

   ```
   word_add (word_add (word z) (word (8 * i))) (word 8) =
     word_add (word z) (word (8 * (i + 1))) /\
   2 EXP (64 * (i + 1)) * (…) + read (memory :> bytes (word z,8 * p)) s18 + … =
     c + nsum {r101 | r101 < i + 1} (…)
   ```

   The first is the pointer-successor word identity; the second is the
   `CONSERV_ZERO` conservation through the store. Neither is branch-determined.

No goal closed. No tactic tail was added; the missing work is named above as
T11.71.3.

## 6. Controls

ARM byte-identity (the branch facts are x86-conditional branches only; the ARM
`b.ls` is not an x86 `ConditionCode`, so the ARM route prints none):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii423/arm.answer
$ wc -c .bench/xcii423/arm.answer
123568 .bench/xcii423/arm.answer
$ sha256sum .bench/xcii423/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii423/arm.answer
```

The ARM `CheckedVerdict` therefore stands unchanged.

Library tests (811 before this change; eight branch-fact tests added):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 819 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The eight new tests are `a_sub_jbe_pair_yields_the_general_branch_fact`,
`a_test_jne_pair_yields_a_relation_fact`,
`the_scan_skips_flag_neutral_instructions`,
`a_branch_after_inc_is_refused_by_name`,
`a_branch_with_no_producer_is_refused_by_name`,
`an_unmodelled_instruction_before_the_branch_is_refused_by_name`,
`the_stream_yields_one_outcome_per_conditional_branch`, and
`the_x86_and_arm_certificates_name_the_same_relation`.

Emitter/decoder integration tests:

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_branch_resolution
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Kernel library:

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 7. The construction record

No `CheckedVerdict` was produced, so the record is left at
`emitter_reproduces: false`, `hand_choices.count: 18`. No hand choice is
retired: the branch facts are now generated, but the candidate does not close
and the terminal arithmetic is still supplied by the harness. The record file
is unchanged.

## 8. What is claimed

* **Claimed:** every decoded x86 conditional branch yields a general fact set
  (condition, flags read, producing compare's operands, reaching flag writes
  with their producer) and is keyed to no routine, register list, task id or
  step count; an unrecognised pair is a named `BranchRefusal`; the six-relation
  `BranchPredicate` carries the architecture-specific correspondence
  certificate and pins x86 `CF∨ZF` and ARM `¬C∨Z` to the same relation; the
  x86 taken/not-taken constructors gate on the decoded relation; the emitted
  x86 candidate is byte-identical and the sealed residual is exactly the four
  obligations above; the ARM answer is byte-identical (`123568 B`,
  `3bee1769…`); 819 library tests, 12 branch-resolution integration tests, 33
  decoder integration tests and the kernel library check pass.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate,
  `emitter_reproduces: true`, or that any of the four obligations is closed.
  The inner-initial blocker is the inner invariant's destination-limb term,
  which is a phase-composition defect (T11.71.3), not a branch fact; the
  zero-trip blocker is the pointer successor and the conservation through the
  store.
