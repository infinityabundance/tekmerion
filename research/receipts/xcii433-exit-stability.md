# XCII.433 — the decoded exit first-write stability (T11.71.3c)

**Status. Partial, fail-closed, fallback rung reached.** The x86 candidate is
re-emitted and its exit simulation **no longer reverts**. The residual count is
still **2**, but the inner-exit residual is no longer the whole `ensures x86`
form: it is now the concrete post-store frame arithmetic, with the two
stability cuts (`read R14 s2 = read R14 s1`, `read R15 s3 = read R15 s1`)
discharged and carried as hypotheses. No `CheckedVerdict` landed, so nothing is
claimed closed. The accumulator residual is unchanged. ARM is byte-identical,
the 862 library tests pass, and the kernel-library check shows no drift.

The short version:

* `ExitFrame` now carries a decoded `first_write` map: for each register the exit
  writes, the 1-based local exit-step index of its first write. The state before
  exit step `k` is `s{k}` (the pre-store state is `s1`; exit step 1 is the
  store), so the stability fact is `read REG s{k} = read REG s1`.
* `stability_facts` renders, for every register the invariant mentions, either
  `read REG <final> = read REG s1` (never written) or `read REG s{k} = read REG s1`
  (first written at exit step `k`); a first write at step 1 is vacuous and emits
  nothing. The `is_unchanged` filter is gone.
* The x86 exit simulation's two carry cuts are now taken from that decoded map.
  The previous text used the `mov`-input states `s4`/`s5`, which are the
  post-`adc` values and do not close. The decoded first-write states are
  `R14 -> s2`, `R15 -> s3`, the same pattern the trusted ARM answer uses
  (`read X7 s2`, `read X8 s3`).

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          23           0          64          87
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

One HOL process at a time. Available memory stayed above `3 × 12G` at every
start. The stamped kernel `.bench/hol-light-stamp3`, the x86 library
`.bench/xcii34/gen`, the frozen statement `.bench/xcii339/x86madd/query.txt` and
the object `.bench/s2n-bignum/x86/generic/bignum_madd.o` were reused. Cargo, the
emitters and the reproduction ran under `tools/cap.sh 8G`; the kernel library
check and the sealed unit under `tools/cap.sh 12G`. **No cap fired.** Artefacts
were written only under `.bench/xcii433/` (git-ignored).

## 2. Build and reproduce

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86 --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.99s
cap.sh: group=1398884 rc=0 sampled_group_peak_rss_kb=1653616 max_process_vmhwm_kb=1825544

$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii433/x86.cand.answer
ROUTE_REASON reason=pass-transport accumulator=["R13", "R14", "R15"] store_value=R13 shift_words=["R14", "R15"] product=["RAX", "RDX"] counter=RBX
ROUTE_REASON reason=exit-frame written=["r13", "r14", "r15", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
wrote .bench/xcii433/x86.cand.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=128973
cap.sh: group=1400833 rc=0 sampled_group_peak_rss_kb=139036 max_process_vmhwm_kb=139936

$ sha256sum .bench/xcii433/x86.cand.answer
0d663ff06f1548b2fa1b29ec3e1a9cbfd2191cd51e980164fc2f43e8c4acbf52  .bench/xcii433/x86.cand.answer
$ wc -c .bench/xcii433/x86.cand.answer
128973 .bench/xcii433/x86.cand.answer
```

The answer grew from XCII.432's `7d6869f4…` / 128676 B to `0d663ff0…` / 128973 B
because the decoded stability facts now include the written registers
(`read R13 s4`, `read R14 s2`, `read R15 s3`, …) at their first-write states.

### 2a. The decoded exit steps (ground truth for the numbering)

The effect decoder emits the exit range as (`.bench/xcii433/` debug capture):

```
step 1: add qword ptr [rsi], r13   store; writes memory only
step 2: adc r14, 0x0               first write of r14  -> state s2
step 3: adc r15, 0x0               first write of r15  -> state s3
step 4: mov r13, r14               first write of r13  -> state s4
step 5: mov r14, r15               writes r14 again
step 6: add rsi, 0x8               first write of rsi  -> state s6
```

With the simulation split after the untaken branch, exit step 1 is the store and
the state before exit step `k` is `s{k}`. The stable read of `r14` therefore ends
at `s2` and of `r15` at `s3`. XCII.432's measured cuts `s4`/`s5` were the
`mov`-input states (the *post-`adc`* values) and are not first-write states;
they are exactly what does not close.

## 3. The sealed run (candidate)

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii433/x86.cand.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii433/sealed1
```

The sealed unit proves all three lemmas:

```
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
NESTED_PRODUCT_BRIDGE hyps=0 mask=[1,2,3]
```

The sealed manifest binds the answer bytes to this run:

```
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii433/x86.cand.answer sha256=0d663ff06f1548b2fa1b29ec3e1a9cbfd2191cd51e980164fc2f43e8c4acbf52
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii433/sealed1/answer.fed sha256=0d663ff06f1548b2fa1b29ec3e1a9cbfd2191cd51e980164fc2f43e8c4acbf52
```

(The sealed run was taken before a cosmetic re-patch of `emit.rs`; the re-emitted
answer has the identical sha256, `0d663ff0…`, so the sealed unit certifies the
current artefact.)

It measures:

```
===RESIDUAL===
2 subgoals (2 total)
```

The `eventually x86` wrapper is gone from the residual: the exit simulation ran
to `s7` and its two decode cuts are present as assumptions (residual subgoal 1,
hyps 222 and 223):

```
222 [`read R14 s2 = read R14 s1`]
223 [`read R15 s3 = read R15 s1`]
```

**Residual 1 — the post-store frame arithmetic** (verbatim conclusion):

```
`word_add (word_add (word z) (word (8 * i))) (word 8) =
 word_add (word z) (word (8 * (i + 1))) /\
 2 EXP (64 * (i + 1)) *
 (2 EXP 64 *
  val
  (word_add (read R15 s0)
  (word
  (bitval
  (2 EXP 64 <=
   val (read R14 s0) +
   0 +
   bitval
   (2 EXP 64 <=
    val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) +
    val (read R13 s1)))))) +
  val
  (word_add (read R14 s0)
  (word
  (bitval
  (2 EXP 64 <=
   val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) +
   val (read R13 s1)))))) +
 read (memory :> bytes (word z,8 * p)) s7 +
 2 EXP (3 * 64) *
 nsum {r101 | r101 < i + 1}
 (\r101.
      2 EXP (64 * r101) *
      nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. c4 k1)) =
 c +
 nsum {r101 | r101 < i + 1}
 (\r101.
      2 EXP (64 * r101) *
      nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
      (\k1.
           bigdigit b (r101 - ((r101 + 1) - n + k1)) *
           bigdigit a ((r101 + 1) - n + k1)))`
```

**Residual 2 — the inner-body accumulator** (unchanged from XCII.432, verbatim
conclusion):

```
`exists plo hp k1 k2 a13 a14 a15.
     18446744073709551616 = 2 EXP 64 /\
     340282366920938463463374607431768211456 =
     18446744073709551616 * 18446744073709551616 /\
     6277101735386680763835789423207666416102355444464034512896 =
     340282366920938463463374607431768211456 * 18446744073709551616 /\
     a13 +
     18446744073709551616 * a14 +
     340282366920938463463374607431768211456 * a15 =
     18446744073709551616 * h0 + l0 /\
     plo + 18446744073709551616 * hp =
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
     (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) /\
     a13 + plo = val sum_s4 + 18446744073709551616 * k1 /\
     a14 + hp + k1 = val sum_s5 + 18446744073709551616 * k2 /\
     a15 + k2 =
     val sum_s6 +
     18446744073709551616 *
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)`
```

Verdict, verbatim:

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Cap lines:

```
cap.sh: group=1386637 rc=0 sampled_group_peak_rss_kb=483456 max_process_vmhwm_kb=483456
cap.sh: group=1386265 rc=5 sampled_group_peak_rss_kb=39720 max_process_vmhwm_kb=6224
```

## 4. What changed and why it is the fallback, not a closure

The fallback rung was: *the exit simulation no longer reverts, and the residual
is a strictly smaller named goal.* Both hold.

* **No revert.** The previous residual 1 was the entire
  `eventually x86 (...) s0 s'` from `read RIP s = word (pc + 101)` to
  `read RIP s = word (pc + 124)`: the exit `TRY` had thrown at its stability cuts
  and restored the whole goal. The current residual 1 is the single post-store
  arithmetic equation above, at `s7`, with no `eventually` and no `MAYCHANGE`.
* **Which cuts closed.** The decoded first-write facts `read R14 s2 = read R14 s1`
  and `read R15 s3 = read R15 s1` are discharged from the kept step equations and
  appear as residual hypotheses 222/223. The old `s4`/`s5` cuts were the
  post-`adc` values and could not close.
* **Still unclosed.** Residual 1 is the frame rewrite (`znew` must be the
  post-store destination word, not `val (read R13 s1)`) plus the store word; the
  accumulator residual 2 is blocked by the missing operand-pointer facts in the
  inner invariant (`derive_pointer_components` refuses the x86 shape). Neither is
  addressed here. Residual count stayed 2; the exit residual is strictly smaller
  and named.

## 5. Controls (no regression)

Library tests (859 baseline + 3 net new = 862):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 862 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=1399343 rc=0 sampled_group_peak_rss_kb=2919552 max_process_vmhwm_kb=3016220
```

New `exit_frame` tests: `a_never_written_register_is_stable_to_the_final_state`,
`a_register_first_written_at_step_four_is_stable_to_s4`,
`a_register_first_written_by_the_first_step_has_no_fact`, plus the rewritten
`stability_facts_cover_both_unchanged_and_written_registers`.

Kernel library (no drift):

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1393288 rc=0 sampled_group_peak_rss_kb=44256 max_process_vmhwm_kb=6192
```

ARM byte-identity:

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii433/arm.answer
wrote .bench/xcii433/arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=1400874 rc=0 sampled_group_peak_rss_kb=138504 max_process_vmhwm_kb=139428
$ sha256sum .bench/xcii433/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii433/arm.answer
$ wc -c .bench/xcii433/arm.answer
123568 .bench/xcii433/arm.answer
```

## 6. Repository state

```
$ tools/receipt_state.sh
base=63cb3ddaa35a463b342c2bce85b759ce7e9aef85 branch=staging remote=63cb3ddaa35a463b342c2bce85b759ce7e9aef85 worktree=dirty
```

The worktree carries the source changes and this receipt; nothing was committed
or pushed. Only `src/tools/arith_derive/exit_frame.rs` and `src/tools/emit.rs`
changed (`git diff --stat`: `exit_frame.rs` +104/−17, `emit.rs` +23/−2). No
`TODO.md`, `CLAIMS.md`, `research/axis-a/**`, `tools/*.ml`, `positional.rs`,
`hand_choices` or construction record was edited; the kernel library and ARM
output are unchanged.

## 7. What is claimed

* **Claimed:** the x86 candidate is re-emitted as `0d663ff0…`, 128973 B; the
  sealed unit proves `NESTED_PASS_TRANSPORT`, `NESTED_PASS_STEP` and
  `NESTED_PRODUCT_BRIDGE` with `hyps=0`, mask `[1,2,3]`; the exit simulation no
  longer reverts — residual 1 is the post-store frame arithmetic at `s7` with
  the decoded first-write cuts `read R14 s2 = read R14 s1`, `read R15 s3 = read R15 s1`
  as hypotheses; the residual count is 2 (exit frame + accumulator); ARM is
  byte-identical (`3bee1769…`, 123568 B); 862 library tests and the
  kernel-library check pass.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, closure of the
  exit frame or the accumulator, or a reduction of the residual count. The
  brief's stated points `R14 -> s4` / `R15 -> s5` were the old `mov`-input cuts;
  the decoded first-write states are `s2`/`s3`, and only those close.
