# XCII.419 — the emitter derives the decoded diagonal index; the x86 terminal conservation conjunction closes

**Status.** **Partial, fail-closed.** The invariant's diagonal index (XCII.417 §5 gap 1) is now
derived from the decoded instruction effects, not from the x86 store offset applied a second
time.  The emitted x86 invariant and inner body use the decoded diagonal `a[((r + 1) - n) + k]`
(sum `r`), and the sealed run reaches **5** residual subgoals instead of 6: the terminal
conservation conjunction is discharged.  The remaining five are the pre-existing open body
obligations that XCII.417 §4 already named (three `ensures x86`, one `ALL (nonoverlapping …)`,
one `forall i' … ensures`).  The sealed path still returns **no `CheckedVerdict`**, so the
construction record stays `emitter_reproduces: false`, `hand_choices.count: 18`.

The ARM answer is byte-identical to the XCII.417 re-sealed answer (123568 B, `3bee1769…`), so its
`CheckedVerdict` stands.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          42           0          56          99
Swap:            125           0         125
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  109G  92% /mnt/1tb_kingston
```

One HOL process at a time.  The stamped kernel `.bench/hol-light-stamp3` and the
`.bench/xcii34/gen` x86 library were reused (no rebuild).  Every allocating command ran through
`tools/cap.sh` (`8G` cargo, `12G` HOL).  No cap fired; available memory stayed above 3× the 12G
cap.

## 2. The index is read from the decoded addressing, not from the store offset

`OuterIndexRelation::derive` (`eliminate.rs`) decodes the x86 outer loop from the ELF.  For
`bignum_madd.o` it finds the role-X pointer-stride RMW: `rsi` is the destination base, advanced by
`add rsi, 0x8` per pass (`induction=41`), and `r10` is advanced by `inc r10` at the loop head
(`counter_step=15`) **before** the write.  The two inner operand loads are
`mov rax, qword ptr [r11 + rbx*8]` on the `y` array and `mul qword ptr [r12]` on the `x` array
(`r12` post-incremented by `add r12, 0x8`).  With `rax = r10 - n`, `rbx = min(r10, m)`,
`rdx = r10 - rbx`, `lea r12, [rcx + rax*8]`, `lea r11, [r9 + rdx*8 - 0x8]`, the two limb indices
at inner progress `k1` are

```
y: rdx - 1 + (min(r10,m) - k1) = r10 - (r10 - n) - 1 - k1 = n - 1 - k1
x: (r10 - n) + k1
```

so their sum is `r10 - 1` **in the write-time counter** `r10`.  That is the recorded
`sum = counter + positional_offset` with `positional_offset = -1`.

The invariant binds the **loop-head** counter, which for x86 is the pass index `j`: the invariant
carries `read R10 s = word k`, and the body increments `r10` to `k + 1` before the store.  The
positional sums are already rendered under the change of variable the codebase uses for the
`-1` reindex (`PositionalSum::reindexed_body` / `reindex_counter`):

```
binder = counter + positional_offset        (offset -1: counter = binder + 1)
```

The recorded `sum` is `counter + positional_offset`, so in the binder

```
sum_binder = (binder + 1) + (-1) = binder
```

i.e. the diagonal is the binder itself.  `inner_operand_indices` was rendering
`IndexExpr::Register(outer_counter)`, which the role map renames to the binder, and **then** adding
`positional_offset` again: `plus(positional_offset + 1) - n = binder - n`, one limb below the
decoded `binder + 1 - n`.  The offset belongs to the raw counter and cancels in the binder; applying
it to the binder is the XCII.417 gap-1 off-by-one.

The corrected pair, in the binder, is therefore

```
start = (binder + 1) - n
left  = start + k1
right = binder - left
```

with `left + right = binder`.  This is exactly `KernelPlan::diagonal_start_in` and the pair the
committed capture harness uses.  The numeric witness is the harness's `MADD_INDEX_2X2`
(kernel-proved, read-only; not edited here): with `m = n = 2`, `a = (1,2)`, `b = (3,4)`, the
corrected pair gives `3 + 2^64·10` (the diagonal), the old `a[(r-n)+k]` index gives
`3 + 2^64·9`.

No routine name, task id or register list is used.  The only inputs are the decoded
`positional_offset` and the reindex the positional sums already perform.  ARM has
`positional_offset = 0`, so the same expression is unchanged byte for byte.

## 3. The change

`src/tools/arith_derive/positional.rs::inner_operand_indices` now builds the rendered pair in the
binder:

```rust
let start = IndexExpr::Sub(
    Box::new(plus(1)),                        // (binder + 1)
    Box::new(IndexExpr::Term(len_n.to_string())),
);
let left  = IndexExpr::Add(Box::new(start), Box::new(IndexExpr::Binder));
let right = IndexExpr::Sub(Box::new(plus(0)), Box::new(left.clone()));  // binder - left
```

The decode check is unchanged: the recorded `operand_left + operand_right` must equal the decoded
`sum = outer_counter + positional_offset`, so a non-diagonal or mis-decomposed pair is still
refused (`NotADiagonal`), never guessed.

The unit test `the_x86_diagonal_is_reindexed_to_the_binder_and_not_shifted_again` (was
`the_x86_diagonal_uses_the_decoded_offset_and_not_matching_indices`) pins the corrected pair and
asserts the old `((r10 - n) + k)` form is not produced.

## 4. Emitted before / after (same decoded plan)

Old invariant summand (`.bench/xcii418/emitted3.tactic`):

```
bigdigit b (((r101 - 1) - ((r101 - n) + k1))) * bigdigit a (((r101 - n) + k1))
```

New invariant summand (`.bench/xcii419/emitted.tactic`):

```
bigdigit b (r101 - (((r101 + 1) - n) + k1)) * bigdigit a ((((r101 + 1) - n) + k1))
```

New inner body summand:

```
bigdigit b ((i - (((i + 1) - n) + j))) * bigdigit a ((((i + 1) - n) + j))
```

The bound `MIN (r101 + 1) m - ((r101 + 1) - n)` was already the decoded extent and is unchanged;
only the operand pair moved onto it.  The new invariant pair has sum `r101` and matches the
correct-index bridge H40 (`MADD_BIGDIGIT_SUM_READ`) that XCII.418 proved in place.

The emitted answer is 92547 B, sha256
`37cda4ff6398657a4c5afe9209ae948739592f52b6173fd99fa82a836ce71f79`.

## 5. The sealed run (verbatim)

Inputs unchanged: frozen statement `.bench/xcii339/x86madd/query.txt` (sha256 `2d220a28…`), object
`.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256 `2cd7c6ce…`), expected conclusion
`00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii419/emitted.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii419/sealed
...
cap.sh: group=227506 rc=0 sampled_group_peak_rss_kb=365448 max_process_vmhwm_kb=365768
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
===RESIDUAL===
5 subgoals (5 total)
...
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

No tactic exception and no marker failure: the tactic runs to a residual.  The five goals, in
order, are the pre-existing open obligations:

1. `ensures x86` `RIP = pc + 101 → pc + 124` (inner-end → outer-test epilogue).
2. `ALL (nonoverlapping (word z,8 * p)) [word pc,143; word y,8 * n; word x,8 * m]` (the hypothesis
   lists `x` before `y`; a pure list-order residual).
3. `forall i'. … ensures x86` `RIP = pc + 76 → pc + 101` (inner body recursion).
4. `ensures x86` `RIP = pc + 30 → pc + 76` (outer head → inner head prologue).
5. `ensures x86` `RIP = pc + 30 → pc + 124` (outer head → outer test).

For comparison, the XCII.418 residual was 6 goals with the same five plus, first, the terminal
conservation conjunction

```
read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
(m + n <= p
 ==> 2 EXP (64 * p) * val cout + read (memory :> bytes (word z,8 * p)) s3 = a * b + c)
```

That goal is gone.  The corrected invariant pair is what the terminal carry now consumes, so the
`CONJ1` premise that previously failed (`H17` sum `r101 - 1` versus the decoded `H40` sum `r101`)
now matches.

## 6. The construction record: unchanged, with reason

The sealed path does not return a `CheckedVerdict`, so per the task the record is left at
`emitter_reproduces: false` and `hand_choices.count: 18`.  This is honest: the index is now
emitter-derived and the terminal conjunction is closed, but the proof still does not close from
the emitted candidate, so no hand choice has yet been retired from the record.  The record is the
same file, unchanged.

## 7. Controls

ARM byte-identity (the shared lowering, `positional_offset = 0`, unchanged):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii419/arm.answer
$ wc -c .bench/xcii419/arm.answer
123568 .bench/xcii419/arm.answer
$ sha256sum .bench/xcii419/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii419/arm.answer
```

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 801 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Emitter test (new assertions pin the corrected invariant and body indices):

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive \
    the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged
test result: ok. 1 passed; 0 failed; ... 31 filtered out
```

Kernel library:

```
$ tools/check_kernel_library.sh --cap 12G --timeout 1800
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 8. What is claimed

* **Claimed:** the invariant's diagonal index is derived from the decoded pointer/limb addressing
  and the existing `-1` reindex, with no routine or register constant; the emitted x86 invariant
  and inner body use `a[((r+1)-n)+k] * b[r-((r+1)-n+k)]` (sum `r`); the terminal conservation
  conjunction closes; the residual is exactly the five pre-existing open obligations; the ARM
  answer is byte-identical; the 801 library tests and the kernel library check pass.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate, `emitter_reproduces: true`, or
  that the five body obligations are closed.  Coverage, the construction record and the hand-choice
  count are unchanged.
