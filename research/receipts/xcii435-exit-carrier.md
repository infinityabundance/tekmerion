# XCII.435 — the x86 madd exit carrier closes: sealed residual 2 → 1

## 1. Status

**The exit conservation closes at the sealed unit.** The emitted answer now leaves
**1 residual**, down from 2: the pointer-successor conjunct and the post-store
three-word conservation are both discharged.  The remaining residual is the
inner-body accumulator existential (the next task), quoted verbatim below.  No
`CheckedVerdict` was produced: one residual remains, so the theorem as a whole is
still not closed and nothing is claimed closed.

The single residual, verbatim from `.bench/xcii435/sealed6/verdict.transcript`:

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

No occurrence of `EXIT_CONSERVATION_UNCLOSED` appears in the transcript.

## 2. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          20           0          66          86
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  106G  92% /mnt/1tb_kingston
```

## 3. Emitted answer

```
$ sha256sum .bench/xcii435/x86.new.answer
d375c3269e32cea530324c5691dbfd2145625100c72ac7ddac4788c9a717fa92  .bench/xcii435/x86.new.answer
$ wc -c .bench/xcii435/x86.new.answer
131548 .bench/xcii435/x86.new.answer
```

The fed answer is byte-identical (manifest):

```
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii435/x86.new.answer sha256=d375c3269e32cea530324c5691dbfd2145625100c72ac7ddac4788c9a717fa92
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii435/sealed6/answer.fed sha256=d375c3269e32cea530324c5691dbfd2145625100c72ac7ddac4788c9a717fa92
```

## 4. The sealed run

Command, exact:

```
tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd.o --answer .bench/xcii435/x86.new.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii435/sealed6
```

Residual:

```
===RESIDUAL===
1 subgoal (1 total)
```

Verdict and the wrapper cap line:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1571977 rc=5 sampled_group_peak_rss_kb=39620 max_process_vmhwm_kb=6228
```

Kernel-process cap line at the tail of `verdict.transcript`:

```
===END===
cap.sh: group=1572367 rc=0 sampled_group_peak_rss_kb=539184 max_process_vmhwm_kb=539216
```

Manifest bindings:

```
exec_ctor=X86_MK_CORE_EXEC_RULE
exec_ctor_mode=explicit
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd.o sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
```

## 5. The four concrete errors and the corrected forms

The first sealed run on the ported close raised and left 2 residuals.  Each cause
was localised by a diagnostic run and corrected; the snippets below are the
tactics the emitter now writes (quoted from the emitted answer).

1. **`Failure("tryfind")` — accumulator RHS association.**  The decoded
   accumulator is right-associated `B*h0 + (l0 + P)`, while the transport
   premise `Cin + Pc` groups `Cin = B*h0 + l0` as `(B*h0 + l0) + P`.  The LHS
   must stay right-associated, so only the RHS is regrouped:

   ```
   FIRST_X_ASSUM (fun th -> ACCEPT_TAC (CONV_RULE (RAND_CONV (REWRITE_CONV[ADD_ASSOC])) (REWRITE_RULE[SUB_0; (ASSUME `read R14 s1 = read R14 s0`); (ASSUME `read R15 s1 = read R15 s0`); (ASSUME `nsum {k:num | k < MIN (i + 1) m - ((i + 1) - n)} (\k. c4 k) = 0`); MULT_CLAUSES; ADD_CLAUSES] th))) ;
   ```

2. **`SUC` versus `+ 1`.**  `GSYM ADD1` (needed for `NSUM_APPEND_ONE`) rewrote
   the inner `r101 + 1` to `SUC r101`, while the instantiated `Cc`/`Si`/`Pc`
   terms use `+ 1`.  The append is followed by an `ADD1` restore, and the one
   application that genuinely needs the `SUC` form converts locally:

   ```
   REWRITE_TAC[GSYM ADD1; NSUM_APPEND_ONE] THEN REWRITE_TAC[ADD1] THEN
   ```

   ```
   REWRITE_TAC[GSYM ADD1] THEN MATCH_MP_TAC (ISPECL [ `a:num` ; `b:num` ; `m:num` ; `n:num` ; `i:num` ] MADD_EXIT_SUM_BOUND) THEN MATCH_ACCEPT_TAC (ASSUME `m < 2 EXP 64`)
   ```

3. **Left-association `CONV_TAC` removed.**  The inherited
   `CONV_TAC (REWRITE_CONV[GSYM ADD_ASSOC])` regrouped an already-matching
   right-associated goal (`A + ((Wt*znew + Rghost) + B3*Cc)`) into
   `A + (Wt*znew + (Rghost + B3*Cc))`, and the transport match failed.  The
   emitted text now goes straight from the rewritten goal to the match:

   ```
   (* the conservation lemma *)
   MATCH_MP_TAC (ISPECL
    [ `2 EXP 64` ; `2 EXP (2 * 64)` ; `2 EXP (3 * 64)` ; `2 EXP (64 * i)` ;
   ...
    NESTED_PASS_TRANSPORT) THEN
   ```

4. **Pre-partition asserted, then rewritten in place.**  Adding the pre-store
   partition as a hypothesis let the pointwise frame's `ASM_REWRITE_TAC[]`
   consume its own pre-partition premise, so `REPEAT CONJ_TAC THENL` saw one
   goal too few.  The partition now rewrites the outer-invariant hypothesis in
   place (no new assumption), and the premise is accepted from that rewritten
   hypothesis:

   ```
   SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
    [ REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN ...
      ... ; ALL_TAC ] THEN
   ```

   ```
   FIRST_X_ASSUM MATCH_ACCEPT_TAC ] ;
   ```

Every step remains fail-closed: the whole close is still `((close) ORELSE (fun g ->
print_string "EXIT_CONSERVATION_UNCLOSED: post-store conservation\n"; ALL_TAC g))`,
so a future regression is a named residual, not a silent revert.

## 6. Controls (no regression)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii435/arm.answer
wrote .bench/xcii435/arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
$ wc -c .bench/xcii435/arm.answer
123568 .bench/xcii435/arm.answer
$ sha256sum .bench/xcii435/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii435/arm.answer
```

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 862 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=1579078 rc=0 sampled_group_peak_rss_kb=2892852 max_process_vmhwm_kb=3032308
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.60s
cap.sh: group=1580586 rc=0 sampled_group_peak_rss_kb=9048932 max_process_vmhwm_kb=3426720
```

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1494445 rc=0 sampled_group_peak_rss_kb=39744 max_process_vmhwm_kb=6180
```

(The kernel-library check reads the kernel-library scripts and the expected-digest
JSON; it does not read `src/tools/emit.rs`, so it is independent of the final
emitter-only corrections.)

## 7. What is claimed / not claimed

**Claimed.** The non-zero x86 madd exit carrier closes at the sealed unit: the
sealed residual count is 1 (the inner-body accumulator existential), the pointer
successor and the post-store three-word conservation are discharged, and the
emitted answer is `d375c326…` / 131548 B with the fed-answer digest equal to it.
The closure is produced by the emitter route from the decoded `PassTransport`
and `ExitFrame` facts (accumulator, shift words, store/shift step indices);
`MADD_EXIT_TOP_BOUND_X`, `MADD_EXIT_SUM_BOUND` and `MADD_SHIFT_NO_TOP` are
emitted once in the x86-only prelude.  ARM is byte-identical
(`3bee1769…`, 123568 B); 862 library tests and 33 `tools_derive` tests pass; the
kernel library has no drift.

**Not claimed.** A `CheckedVerdict`, `hyp=0`, an `axiom_mask` adjudication, or
closure of the inner-body accumulator—the remaining residual is exactly the next
task.  The emitter route still has no `CheckedVerdict` for this target.
`hand_choices`, the construction record, `TODO.md`, `CLAIMS.md`,
`research/axis-a/**`, the kernel library, `positional.rs` and the ARM path were
not edited.

## 8. Receipt state

```
$ tools/receipt_state.sh
base=5d50f47e85573c4f86674cbd320ecb1bf9d9269e branch=staging remote=5d50f47e85573c4f86674cbd320ecb1bf9d9269e worktree=dirty
```

```
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```
