# XCII.422 — the loop frame facts are derived from the decoded stream

**Status.** **Partial, fail-closed.** The threaded loop invariant no longer
transcribes the frame by hand. Four facts are now generated from the decoded
instructions and used in the invariant:

1. the per-pass counter after the prologue (`R10 = i + 1`, from the decoded
   `inc r10`);
2. the argument register the prologue overwrites (`RDX`, from the decoded
   `mov rdx,r10` / `sub rdx,rbx` / `mul`, so it is **not** an invariant);
3. the per-pass destination-pointer offset (`RSI = word_add (word z) (word
   (8*i))`, from the decoded `add rsi,0x8`);
4. the destination store frame (`word_add (word z) (word (8*i))`, from the
   decoded `add qword ptr [rsi],r13`), so `NONSELFMODIFYING` consumes the same
   address.

Each is derived from the decoded effects ([`derive::instruction_effects`]) and
the decoded store footprint, keyed by nothing routine-specific (no register
list, no step count, no task id). A shape that cannot be derived is a named
refusal (`FrameFactRefusal`), never a hand-shaped fallback.

The sealed path still returns **no `CheckedVerdict`**. Four residual subgoals
remain; their invariants are now correct (the counter, pointer and store facts
are the decoded ones). The construction record is unchanged:
`emitter_reproduces: false`, `hand_choices.count: 18`.

The ARM answer is byte-identical (123568 B, `3bee1769…`), so its
`CheckedVerdict` stands.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          28           7           0          88          97
Swap:            125           0         125
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  108G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3` and the
`.bench/xcii34/gen` x86 library were reused (no rebuild). The sealed run was
capped at `12G` and the builds/tests at `8G`; no cap fired.

## 2. The four decoded facts

The object is `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`). The decoded stream trims `ENDBR64`, so the plan's `pc` is the
trimmed base; object addresses are +4. The relevant instructions:

```
object   trimmed   instruction
0x25     0x21      inc    r10
0x3c     0x38      mov    rdx,r10
0x3f     0x3b      sub    rdx,rbx
0x54     0x50      mul    QWORD PTR [r12]
0x6b     0x67      add    QWORD PTR [rsi],r13
0x7c     0x78      add    rsi,0x8
```

The derivation is `arith_derive::derive_frame_facts` (new
`src/tools/arith_derive/frame.rs`). For each frame register it sums the simple,
constant writes inside one outer pass (`per_pass`) and inside the prologue
(`prologue`); any other write marks the register clobbered. The loop counter
must be a unit increment, else the derivation refuses by name. The emitted
route record:

```
ROUTE_REASON reason=frame-advance register=R10 per_pass=1 prologue=1
ROUTE_REASON reason=frame-advance register=R8 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=R9 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RBP per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RCX per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RDI per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RSI per_pass=8 prologue=0
ROUTE_REASON reason=frame-clobbered register=RDX
ROUTE_REASON reason=frame-store address=word_add (word z) (word (8 * i)) region=(word z):int64,8 * p
```

| fact | derived from | rendered |
|---|---|---|
| counter after prologue | `inc r10` (prologue, `per_pass=1`, `prologue=1`) | inner `read R10 s = word (i + 1)` |
| overwritten argument | `mov rdx,r10`, `sub rdx,rbx`, `mul` (`RDX` clobbered) | dropped from the frame |
| per-pass pointer offset | `add rsi,0x8` (`per_pass=8`) | outer `read RSI s = word_add (word z) (word (8 * k))`; inner `… (8 * i)` |
| store frame | `add qword ptr [rsi],r13` (base-only RMW, stride 8) | `contained ((word_add (word z) (word (8 * i))),8) ((word z),8 * p)` |

The store frame reuses `arith_derive::decode_x86_rmw_footprint`, which already
requires exactly one base-only RMW, one `add base, stride` on the same base after
it, and one `inc counter` before it, with no other memory write. It also refuses
when the base's derived `per_pass` differs from the decoded store stride.

## 3. Rendering

`StateRoleMap::lower_frame(index, post_prologue)` renders, at the outer head,
`R = base + per_pass*k`; at the inner head (post-prologue) it renders
`R = base + per_pass*i + prologue`. The counter renders semantically (the rule
fixes its start at zero): outer `word k`, inner `word (index + prologue)`. A
clobbered register is omitted. With no attached frame facts the rendering is
exactly the previous static frame, so every other path and the whole ARM answer
are unchanged.

`PositionalRelation::outer_invariant` uses the outer form; the threaded
`outer_invariant_ghosted` now uses the post-prologue form. The emitted
invariants:

```
outer: read R10 s = word k /\ read R8 s = word n /\ read R9 s = word y /\
       read RBP s = word m /\ read RCX s = word x /\ read RDI s = word p /\
       read RSI s = word_add (word z) (word (8 * k)) /\ …

inner: read R10 s = word (i + 1) /\ read R8 s = word n /\ read R9 s = word y /\
       read RBP s = word m /\ read RCX s = word x /\ read RDI s = word p /\
       read RSI s = word_add (word z) (word (8 * i)) /\ …
```

`RDX` is gone from both. The outer initial obligation adds `WORD_ADD_0` (x86
only) so `word_add (word z) (word (8*0))` reduces at `k = 0`.

## 4. The sealed run (verbatim)

Inputs unchanged: frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), expected conclusion `00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii422/emitted.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii422/sealed
cap.sh: group=503996 rc=0 sampled_group_peak_rss_kb=407176 max_process_vmhwm_kb=407176
adjudicator=…/target/debug/adjudicate sha256=d5363b50…
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii422/emitted.tactic sha256=7eb398a3ce8ecf05f1b4301b35e126158aa89eaf8985d0d58e5d6dfe2e6ff65e
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

and in the transcript:

```
===RESIDUAL===
4 subgoals (4 total)
```

The emitted x86 candidate is 108838 B, sha256
`7eb398a3ce8ecf05f1b4301b35e126158aa89eaf8985d0d58e5d6dfe2e6ff65e`.

The expected statement digest is unchanged, so the refusal is the open residual,
not a wrong conclusion.

## 5. The four residuals

In residual order, all four now carry the corrected invariant.

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner **exit**. Pre reads
   `R10 = word (i+1)`, `RSI = word_add (word z) (word (8*i))`; post reads
   `R10 = word (i+1)`, `RSI = word_add (word z) (word (8*(i+1)))`; `RDX` is no
   longer named. The arm reverts whole (the store isolation attaches, the
   simulation/conservation tail does not).
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner
   **body**. Pre reads `R10 = word (i+1)`, `RSI = word_add (word z) (word
   (8*i))`. The arm reverts whole (the accumulator preservation).
3. `ensures x86` `RIP = pc + 30 → pc + 76` — the inner **initial**. The branch
   resolves and the arm runs to `s14` (`RIP = pc + 76`). The remaining goal at
   `s14` is:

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

   The first conjunct is now the **true** `word_add (word i) (word 1) =
   word (i+1)` (it was the false `= word i`); the two stale frame conjuncts
   (`R10 = word i`, `RDX = word m`) are gone. What remains is the accumulator
   relation, the c4 zero channel, the word bounds and the `MIN` word identity.
4. `ensures x86` `RIP = pc + 30 → pc + 124` under
   `MIN (i + 1) m - ((i + 1) - n) = 0` — the inner **zero-trip**. The strict
   diagnostic now runs through the store: `NONSELFMODIFYING` no longer fails,
   because the invariant names `RSI` at `z + 8*i` and the decoded store frame is
   stated at the same address. The remaining goal at `s18` is two conjuncts:

   ```
   word_add (word_add (word z) (word (8 * i))) (word 8) =
     word_add (word z) (word (8 * (i + 1))) /\
   2 EXP (64 * (i + 1)) * (…) + read (memory :> bytes (word z,8 * p)) s18 + … =
     c + nsum {r101 | r101 < i + 1} (…)
   ```

   The first is the pointer successor word identity; the second is the
   conservation (`CONSERV_ZERO`) equation.

## 6. What the change measured

* `NONSELFMODIFYING` on the zero-trip store **passes**: the earlier failure
  (`could not prove that updates will not modify the program code`) is gone, and
  the strict diagnostic reaches the post-store arithmetic at `s18`. Before this
  change the invariant said `read RSI = word z` while the store frame was at
  `z + 8*i`.
* The inner-initial counter conjunct is **true**: `word_add (word i) (word 1) =
  word (i+1)`, from the decoded `inc r10`. It was `= word i` before.
* The overwritten `RDX` argument is no longer an invariant, so the stale
  `read RDX = word m` conjuncts are gone from all four obligations.
* The residual count stays **4**. The remaining work is arithmetic inside the
  four obligations (the accumulator/conservation closes and the pointer-successor
  word identity), not a frame transcription.

A `CONV_TAC WORD_RULE` conjunct split was tried on the pointer successor in the
exit and zero-trip final-state steps. It closed the pointer conjunct but left a
second goal, raising the count 4 → 5; it was reverted. The reported artifact is
the reverted one (4 residuals).

## 7. The construction record: unchanged, with reason

The sealed path returns no `CheckedVerdict`, so the record is left at
`emitter_reproduces: false`, `hand_choices.count: 18`. No hand choice is retired:
the frame facts are now generated, but the proof does not close from the emitted
candidate and the terminal arithmetic is still supplied by the harness. The
record file is unchanged.

## 8. Controls

ARM byte-identity:

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii422/arm.answer
$ wc -c .bench/xcii422/arm.answer
123568 .bench/xcii422/arm.answer
$ sha256sum .bench/xcii422/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii422/arm.answer
```

The ARM route derives `X9 per_pass=1 prologue=0`, all other frame advances zero,
and the same store frame; its emitted text is unchanged.

Library tests (804 before this change; seven frame tests added):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 811 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Emitter/decoder integration tests (the x86 test now pins the derived facts):

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; ...
```

Whole suite:

```
$ tools/cap.sh 8G -- cargo test --offline
(no FAILED lines; exit status 0)
```

The seven new library tests are `the_counter_advances_by_one_in_the_prologue`,
`the_destination_pointer_advances_by_the_decoded_stride`,
`an_overwritten_argument_register_is_not_an_invariant`,
`the_store_frame_is_the_decoded_rmw_address`,
`a_non_unit_counter_is_refused_by_name`,
`a_non_affine_counter_is_refused_by_name`, and
`a_store_whose_base_does_not_advance_is_refused_by_name`.

Kernel library:

```
$ tools/check_kernel_library.sh --cap 12G --timeout 1800
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 9. What is claimed

* **Claimed:** the four frame facts named in the brief are generated from the
  decoded stream (`inc r10`; the `mov`/`sub`/`mul` overwrite of `RDX`; the
  `add rsi,0x8` per-pass advance; the base-only RMW store frame) and used in the
  outer and inner invariants; a shape that cannot be derived refuses by name;
  `NONSELFMODIFYING` now consumes the decoded store frame and passes; the inner
  initial counter conjunct is now true; the ARM answer is byte-identical; 811
  library tests, 33 integration tests, the whole suite and the kernel library
  check pass; the sealed residual is exactly the four obligations named in §5
  with the corrected invariant.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate,
  `emitter_reproduces: true`, or that the four remaining obligations are closed.
  The remaining blockers are the arithmetic inside the four obligations (the
  accumulator/conservation closes and the pointer-successor word identity), not
  the frame transcription. Coverage, the construction record and the hand-choice
  count are unchanged.
