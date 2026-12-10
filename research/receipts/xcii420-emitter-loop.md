# XCII.420 — the emitted loop obligations: the list-order goal closes, four remain

**Status.** **Partial, fail-closed.** Two general defects in the emitted inner-loop close are
fixed, with no routine, register list, task id or step count in either. The inner-exit store
isolation now states its sub-block non-overlap over the **statement's own declared span list,
in the statement's order**, so `SUBBLOCK_NONOVERLAPPING` consumes the statement's hypothesis
and the `ALL (nonoverlapping …)` residual **closes**. The inner-initial branch resolution now
bounds the pass index by the **decoded outer extent `p`**, not the `n` operand length (a real
defect: the emitter passed `len_n` into the `i < p` slot). The sealed run drops from **5** to
**4** residual subgoals. The remaining four are the three inner `ensures` obligations and the
zero-trip body; the sealed path still returns **no `CheckedVerdict`**, so the construction
record stays `emitter_reproduces: false`, `hand_choices.count: 18`.

The ARM answer is byte-identical to the XCII.419 answer (123568 B, `3bee1769…`), so its
`CheckedVerdict` stands.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          33           0          64          99
Swap:            125           0         125
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  109G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3` and the
`.bench/xcii34/gen` x86 library were reused (no rebuild). The sealed run was capped at `12G`
and the builds at `8G`; no cap fired, and available memory stayed above 3× the 12G cap.

## 2. The list-order goal is a statement-order problem

`inner_padown_close_checked_with_code_bytes` builds the inner-exit store-isolation subgoal

```
ALL (nonoverlapping store) [ (word pc,code_len); <source arrays …> ]
```

and discharges it with `SUBBLOCK_NONOVERLAPPING` from the statement's
`ALL (nonoverlapping (word z,8 * p)) [ … ]` hypothesis. The lemma rewrites the **same list**:
it is list-order sensitive. The arrays were emitted in the decoded role-map order
(`BTreeMap`, key order), which for `bignum_madd.o` is `y` then `x`, while the statement
declares `x` then `y`. The subgoal therefore could not be matched against the hypothesis and
was left open (the pre-fix residual):

```
ALL (nonoverlapping (word z,8 * p))
 [word pc,143; word y,8 * n; word x,8 * m]
```

with the hypothesis

```
ALL (nonoverlapping (word z,8 * p))
 [word pc,143; word x,8 * m; word y,8 * n]
```

The fix reads the declared order from the statement and sorts the source spans into it:
`declared_source_span_order(query)` returns the bare pointer tokens of the non-overlapping
list in written order (`x`, `y`), and the span list is ordered by their first appearance.
The code span stays first. Nothing is keyed to the routine: the order is the statement's.

ARM declares the same order (`[(word pc,0x94); (x,8 * val m); (y,8 * val n)]`) and its role
order already matched, so the ARM answer is unchanged.

## 3. The inner-initial bound is the decoded outer extent, not `len_n`

The inner-initial branch resolves the decoded `jbe` and needs the pass index bound for
`INNER_JBE_WORD`. The emitter passed `kernel.len_n` into the `i < p` slot of
`x86_padown_branch_resolution`, so it emitted `i < n`. The outer loop runs `p` passes; the
harness uses `i < p`. This is fixed to pass `kernel.outer_extent` (the decoded `p`):

```
-                nn,
+                // The index/decrement bound is the decoded outer extent (`p`),
+                // not the `n` operand length: the outer loop runs `p` passes.
+                &kernel.outer_extent,
```

The emitted face is now `i < p /\ p < 2 EXP 64 ==> i < 2 EXP 64` (previously `i < n …`). This
is a necessary correction; on its own it is not sufficient to close the inner-initial goal (see
§5.3).

## 4. The change

`src/tools/emit.rs` only:

* `declared_source_span_order(query)` — the statement's non-overlapping span order.
* `inner_padown_close_checked_with_code_bytes` takes `span_order: &[String]` and orders the
  source spans by it; the test-facing `inner_padown_close_checked` passes `&[]` (decoded role
  order unchanged).
* `assemble_madd_candidate` passes `declared_source_span_order(query)`.
* the inner-initial branch resolution is bounded by `kernel.outer_extent`.

The emitted x86 answer is 92547 B, sha256
`baf828b92e012f4c4374e56f6bf29ee08a2db1faf42e7cc05ebab38dbf706ce9`.

## 5. The sealed run (verbatim)

Inputs unchanged: frozen statement `.bench/xcii339/x86madd/query.txt` (sha256 `2d220a28…`),
object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256 `2cd7c6ce…`), expected
conclusion `00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii420/emitted.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii420/sealed
...
cap.sh: group=243111 rc=0 sampled_group_peak_rss_kb=367492 max_process_vmhwm_kb=367492
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
===RESIDUAL===
4 subgoals (4 total)
...
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The expected statement digest in the same manifest is `00dd0e49…`, so the statement identity
is unchanged; the refusal is the open residual, not a wrong conclusion.

### 5.1 Closed: the non-overlapping list-order goal

The pre-fix residual `ALL (nonoverlapping (word z,8 * p)) [word pc,143; word y,8*n; word x,8*m]`
is gone. The store-isolation facts are now assumptions in the exit residual's context:

```
19 [`contained (word_add (word z) (word (8 * i)),8) (word z,8 * p)`]
20 [`nonoverlapping (word_add (word z) (word (8 * i)),8) (word pc,143)`]
21 [`nonoverlapping (word_add (word z) (word (8 * i)),8) (word x,8 * m)`]
22 [`nonoverlapping (word_add (word z) (word (8 * i)),8) (word y,8 * n)`]
```

### 5.2 Remaining four, in residual order

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner PADOWN **exit** (inner test → outer
   test). The store-isolation facts attach (§5.1); the simulation/conservation tail does not.
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner **body** preservation.
   The guarded accumulator/pointer close does not attach, so the whole preservation obligation
   remains.
3. `ensures x86` `RIP = pc + 30 → pc + 76` — the inner **initial** (outer head → inner head).
   The branch numeric face now uses `i < p`, but the run still fails at the decoded `jbe`
   step: after stepping `s1`–`s12` the conditional RIP is not concretely decided, and stepping
   `s13` raises `X86_CONV: can't find `read RIP .. = ..` from ths`.
4. `ensures x86` `RIP = pc + 30 → pc + 124` under
   `MIN (i + 1) m - ((i + 1) - n) = 0` — the inner **zero-trip** body. The x86 zero-trip arm
   is emitted as `ALL_TAC`.

### 5.3 What each open residual needs (precise)

* **Inner initial (#3).** The prologue stepper nominates the accumulator words and `memory`,
  but not the decoded compare's flag/operand reads. `x86_padown_branch_resolution` asserts
  `read CF sK ⇔ <numeric>` / `read ZF sK ⇔ <numeric>` with `FIRST_X_ASSUM MATCH_ACCEPT_TAC`;
  when the kept context does not carry that facet in the exact spelling, the assertion cannot
  attach and the conditional RIP stays symbolic. The general home is **T11.66.7
  (decoder-generated frame facts)**: emit the decoded compare's `read CF`/`read ZF` (and its
  operand reads) from the decoded stream, so the numeric face matches without a nomination
  list. This is a decoder gap, named rather than guessed.
* **Inner body (#2) and inner exit (#1).** Both are the guarded accumulator / conservation
  tails; the certificate-driven close does not yet attach to these residuals. Closing them is
  the T11.66.3b construction proper, not a list/order defect.
* **Zero-trip (#4).** The zero-trip close in the emitter is gated on the **ARM** clamp idiom
  (`decoded_padown_idiom`), uses the ARM `b.ls` decision (`prologue_branch_decision`), and
  looks up the branch target with arch `"arm"`. The x86 **taken** edge and its numeric lemma
  are not emitted, so the arm falls back to `ALL_TAC`. A general x86 taken-edge decision
  (and a taken numeric lemma beside `INNER_JBE_WORD`) is the required extension; it is not
  routine-specific, but it is not present.

## 6. The construction record: unchanged, with reason

The sealed path does not return a `CheckedVerdict`, so the record is left at
`emitter_reproduces: false` and `hand_choices.count: 18`. One of the five loop obligations now
closes and the emitter defects behind it are general, but the proof still does not close from
the emitted candidate, so no hand choice has been retired. The record file is unchanged.

## 7. Controls

ARM byte-identity:

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii420/arm2.answer
$ wc -c .bench/xcii420/arm2.answer
123568 .bench/xcii420/arm2.answer
$ sha256sum .bench/xcii420/arm2.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii420/arm2.answer
```

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 801 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Emitter test:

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

* **Claimed:** the inner-exit store-isolation list is derived from the statement's declared
  span order, so the `ALL (nonoverlapping …)` residual closes; the inner-initial pass-index
  bound is the decoded outer extent `p`, not the `n` operand length; the sealed residual drops
  5 → 4; the ARM answer is byte-identical; the 801 library tests, the emitter test and the
  kernel library check pass.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate, `emitter_reproduces: true`,
  or that the four remaining obligations are closed. Coverage, the construction record and the
  hand-choice count are unchanged.
