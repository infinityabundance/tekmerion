# XCII.418 — the `c4` overflow channel and the `bigdigit`/`val` bridge are inlined as general x86 lemmas

**Status.** **Partial, fail-closed.** Gaps 2 and 3 of XCII.417 §5 are ported into the library the
emitter inlines, as general lemmas with no routine, register-list or task-id branch:

* the decoded top overflow channel `c4` (a function of the product position, at the maximal
  admissible three-word contents) with `C4_PREFIX_INDEX` and `C4_OVERFLOW_ZERO_X86`;
* the limb-level `bigdigit` ↔ `val` bridge `BIGDIGIT_BYTES64_VAL`, and its triangular form
  `MADD_BIGDIGIT_SUM_READ` under both `nsum`s.

All are `hyps=0`, mask `[1,2,3]`, and load in the emitted x86 session.  The emitted x86 candidate
now cancels the transported `c4` lane with `C4_OVERFLOW_ZERO_X86` and proves the correct-index
bridge `s_big = d_rhs` with `MADD_BIGDIGIT_SUM_READ` plus the existing `REINDEX`/`DIAG_TRUNC`
chain.  The sealed path still returns no `CheckedVerdict`: it reaches the same terminal
conservation conjunction, but the only surviving mismatch is **gap 1**, the invariant's diagonal
index (`a[(r-n)+k]` instead of the decoded `a[((r+1)-n)+k]`).  The terminal goal count is unchanged
at 6; the first goal's hypotheses changed materially (§5).  Gap 1 is not attempted here.

The ARM answer is byte-identical to the XCII.417 re-sealed answer (123568 B, `3bee1769…`), so its
`CheckedVerdict` stands (§6).

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          43           0          56         100
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  109G  92% /mnt/1tb_kingston
```

One HOL process at a time; the stamped kernel `.bench/hol-light-stamp3` and the prelude
`.bench/xcii34/gen` were reused (no rebuild).  Cargo ran through `tools/cap.sh 8G`; the HOL replay
and the sealed capture through `tools/cap.sh 12G`.  No cap fired.  Available memory stayed above
3× the 12G cap.

## 2. The ported lemmas (statements and kernel facts)

The reference is the committed harness `tools/x86_madd_exit.capture.ml` (read, not edited).  The
proof text is moved verbatim into `tools/madd_bridge_x86_check.ml`.  Replayed in the genuine x86
prelude with `ACC_BOUND_3WORD` (the one core dependency) prepended:

```
$ bash .bench/xcii339/x86-replay.sh .bench/xcii418/replay/lemmas.ml \
    .bench/xcii418/replay/work \
    '("c4",c4);("C4_PREFIX_INDEX",C4_PREFIX_INDEX);("C4_OVERFLOW_ZERO_X86",C4_OVERFLOW_ZERO_X86);("BIGDIGIT_BYTES64_VAL",BIGDIGIT_BYTES64_VAL);("MADD_BIGDIGIT_SUM_READ",MADD_BIGDIGIT_SUM_READ)'
=== replay exit rc=0 ===
c4 hyps=0 mask=[]
C4_PREFIX_INDEX hyps=0 mask=[1,2,3]
C4_OVERFLOW_ZERO_X86 hyps=0 mask=[1,2,3]
BIGDIGIT_BYTES64_VAL hyps=0 mask=[1,2,3]
MADD_BIGDIGIT_SUM_READ hyps=0 mask=[1,2,3]
===REPLAY_OK===
```

`c4` is a `new_definition`, so its own mask is empty (no axiom is used to introduce it); the four
proof lemmas have the standard mask.  Statements:

```
c4 = \t:num.
       ((2 EXP 128 - 1) + (2 EXP 64 - 1) + (t + 1) * (2 EXP 64 - 1) EXP 2) DIV (2 EXP 192)

C4_PREFIX_INDEX
  !m n r t. m < 2 EXP 64 /\
            t < (MIN (r + 1) m) - ((r + 1) - n)
            ==> c4 t = 0

C4_OVERFLOW_ZERO_X86
  !m n p. m < 2 EXP 64
      ==> 2 EXP (3 * 64) *
          nsum {r | r < p} (\r. 2 EXP (64 * r) *
            nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0

BIGDIGIT_BYTES64_VAL
  !base:int64 len (v:num) (s:x86state) u.
      read (memory :> bytes (base,8 * len)) s = v /\ u < len
      ==> bigdigit v u =
          val (read (memory :> bytes64 (word_add base (word (8 * u)))) s)

MADD_BIGDIGIT_SUM_READ
  !m n p (a:num) (b:num) (baseX:int64) (baseY:int64) (s:x86state).
      read (memory :> bytes (baseX,8 * m)) s = a /\
      read (memory :> bytes (baseY,8 * n)) s = b
      ==> nsum {r101 | r101 < p}
            (\r101. 2 EXP (64 * r101) *
                 nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
                      (\k1. bigdigit b (r101 - ((r101 + 1) - n + k1)) *
                            bigdigit a ((r101 + 1) - n + k1)))
        = nsum {x9 | x9 < p}
            (\x9. 2 EXP (64 * x9) *
                 nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
                      (\k1. val (read (memory :> bytes64
                            (word_add baseX (word (8 * ((x9 + 1) - n + k1))))) s) *
                            val (read (memory :> bytes64
                            (word_add baseY (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s)))
```

None of these names a routine, a register list, a task id or a step count; `c4` is the fourth word
of the decoded three-word accumulator window at product position `t`, not a `madd` constant.

## 3. The inlining mechanism

`tools/madd_bridge_x86_check.ml` is a new canonical script.  `src/tools/arith_derive/madd_library.rs`
gains:

* `MADD_BRIDGE_X86_SCRIPT` and `parse_blocks_with_definitions` (the core parser still selects only
  `prove` blocks, so the core script's `lowdigits` definition is still *not* inlined);
* in `madd_library_from_repo_for_state`, after the closure of `MADD_ROOTS` over the core and x86
  prelude scripts, the bridge script's blocks are appended, in source order, only when
  `state_type == "x86state"`.  A bridge id that collides with the closure is a typed error.

The bridge lemmas are monomorphic in the state (`read`/`memory` are), so the ARM library and answer
are untouched.  The generated x86 library is `ARM library with the state binders changed` followed
by the bridge script; the test
`tests/tools_derive.rs::the_x86_support_library_differs_only_in_the_state_binders` pins exactly
that composition and that the ARM library does not carry any of the five bridge blocks.

## 4. Wiring the exit (no routine branch)

`render_discovered_invariant_exit` now receives the state type and, for `x86state` only, inserts two
arity-safe steps before the terminal stitch:

1. `C4_OVERFLOW_ZERO_X86` at `p` rewrites the transported conservation's
   `2 EXP (3 * 64) * nsum … c4` to `0` (`RULE_ASSUM_TAC(REWRITE_RULE[th; ADD_CLAUSES])`);
2. `MADD_BIGDIGIT_SUM_READ` at `(m,n,p,a,b,word x,word y,s3)` proves the correct-index bridge and
   installs it with `RULE_ASSUM_TAC`, then `ASSUME_TAC` so the residual records it.

Both are `TRY`-wrapped `SUBGOAL_THEN … THENL [proof; ALL_TAC]`: if a helper stays open it leaves
exactly its own subgoal and cannot replicate the chain.  The terms are the decoded kernel's
(`len_m`, `len_n`, `len_p`, the operand pointers from the role map); the only selection is the
state type, the same selection that chooses the x86 prelude.

## 5. The sealed x86 run (verbatim)

Inputs unchanged: frozen statement `.bench/xcii339/x86madd/query.txt` (sha256 `2d220a28…`), object
`.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256 `2cd7c6ce…`), expected conclusion
`00dd0e49…`.  The emitted answer is 92523 B, sha256
`7cd1241240832cda36adc615cb3e7174f95f46b61dd685d6a105c25bc4068eb9`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii418/emitted3.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 …
cap.sh: group=191616 rc=0 sampled_group_peak_rss_kb=361112 max_process_vmhwm_kb=361464
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
===RESIDUAL===
6 subgoals (6 total)
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

There is no tactic exception and no marker failure: the tactic runs to a residual.  The library
lemmas are evaluated as part of the answer, so a failed `prove` would have raised before the tactic.

The decisive first subgoal is still the terminal conjunction.  Its hypotheses now show the two
ported facts in place.  The transport used by the close (the loop rule's exit conservation, bound
`p`) has the `c4` lane **cancelled**:

```
17 [`2 EXP (64 * p) * (2 EXP 64 * val (read R14 s3) + val cout) +
      read (memory :> bytes (word z,8 * p)) s3 =
      c +
      nsum {r101 | r101 < p}
      (\r101. 2 EXP (64 * r101) *
           nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
           (\k1.
                bigdigit b (r101 - 1 - (r101 - n + k1)) *
                bigdigit a (r101 - n + k1)))`]
```

and the correct-index bridge is a derived hypothesis:

```
40 [`nsum {r101 | r101 < p}
      (\r101. 2 EXP (64 * r101) *
           nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
           (\k1.
                bigdigit b (r101 - ((r101 + 1) - n + k1)) *
                bigdigit a ((r101 + 1) - n + k1))) =
      nsum {k | k < p}
      (\k. 2 EXP (64 * k) *
           nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))`]
```

H17 and H40 cannot meet: H17's operand pair is the emitted `(r101 - 1 - (r101 - n + k1), r101 - n + k1)`
(sum of indices `r101 - 1`), while the decoded diagonal H40 uses
`(r101 - ((r101 + 1) - n + k1), (r101 + 1) - n + k1)` (sum `r101`).  That is gap 1 exactly.  The
`CONJ1` premise therefore still fails, and the terminal conjunction remains the first residual.

Remaining gaps, precisely:

* **Gap 1 — remains.** The invariant's diagonal index.  `inner_operand_indices` still applies the
  store offset `-1` to the loop-head counter for the operand pair.  Correcting it invalidates the
  inner body/back-edge derivations and is a separate construction; not attempted here.
* **Gap 2 — supplied.** `c4` is defined (from the decoded accumulator word roles) and
  `C4_OVERFLOW_ZERO_X86` cancels the transport's `c4` lane; `C4_PREFIX_INDEX` is inlined for the
  body/prefix use.  The residual's H17 is `c4`-free.
* **Gap 3 — supplied.** `BIGDIGIT_BYTES64_VAL` / `MADD_BIGDIGIT_SUM_READ` are inlined and the
  correct-index bridge `s_big = d_rhs` is proved in place (H40).  It cannot rewrite H17 until gap 1
  is corrected.

The other five residuals are the pre-existing open obligations (three `ensures`, one
`ALL (nonoverlapping …)`, one `forall i'`); none is new and none is a target branch.

## 6. The ARM answer is unchanged

The ARM library and answer are byte-identical to XCII.417.  The pinned answer is 123568 B, sha256
`3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f`, and its XCII.417 re-seal is a
`CheckedVerdict` (conclusion `de78735c…`, `hyp=0`, `mask=[1,2,3]`).  The tests that pin the ARM
bytes pass unchanged, so no new ARM HOL run was needed:

```
$ cargo test --offline --test tools_derive \
    the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged
test the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged ... ok
```

## 7. Tests and clippy

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 801 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets
Finished `dev` profile [unoptimized + debuginfo] target(s)
```

New/updated tests:

* `the_x86_support_library_differs_only_in_the_state_binders` — the x86 library is the ARM library
  with only the state binders changed, then the bridge script; the ARM library carries none of the
  five blocks.
* `the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged` — the emitted x86 answer
  inlines the five blocks and cites `C4_OVERFLOW_ZERO_X86` and `MADD_BIGDIGIT_SUM_READ` at the
  exit; the ARM pin is unchanged.

## 8. What is claimed

* **Claimed:** gaps 2 and 3 are general, kernel-checked lemmas (`hyps=0`, mask `[1,2,3]`), inlined
  into the emitted x86 library with no routine/task branch; the emitted x86 candidate cancels the
  `c4` lane and proves the correct-index bridge in place; the sealed run reaches the terminal
  conservation residual with gap 1 as its only remaining blocker; the ARM answer is unchanged.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate, `emitter_reproduces: true`, a
  closed terminal conjunction, or that gap 1 is fixed.  Coverage and the construction record are
  unchanged.

Commit: the `staging` commit that carries this receipt (see `git log -1`).
