# XCII.483 (T11.88.9) — schedule-independent exit split; the nine reorders' exact residual

**Task.** The nine newly emitting `schedule_reordering` variants of x86
`bignum_madd` fail the sealed kernel with a tactic exception. Make the generated
closing schedule-independent so they close, or name the exact smaller residual.

**Result in one line.** The requested schedule dependence — a hard-coded
"store is step 2" split — was removed: the pre-store split point and the ghost
state are now decoded from `ExitFrame::store_index`. The nine failures are **not**
caused by the store position (the store is simulation step 2 in all nine); they
are caused by the reorder moving the carry promotions (`mov r14,r15`, and in 041
also `mov r13,r14`) to *after* the outer test, so the inner-exit epilogue cut
never reaches the invariant `2 EXP (64*(i+1)) * (2 EXP 64*val (read R14 s') +
val (read R13 s'))`. The nine therefore **do not close**; each exact failure is
named in §5. No claim of a checked verdict is made for any of the nine.

---

## 1. Environment

`free -g` before the work (verbatim):

```
               total        used        free      shared  buff/cache   available
Mem:             125          54          68           0           3          70
Swap:            125          87          38
```

`free -g` before the kernel batch (verbatim):

```
               total        used        free      shared  buff/cache   available
Mem:             125          48          68           0          10          77
Swap:            125          87          38
```

Disk `/dev/nvme1n1p1 1.3T 1.2T 82G 94% /mnt/1tb_kingston` (82 G ≥ 3 G).
`.bench/` is git-ignored. All allocating commands ran through `tools/cap.sh`:
8 G for cargo/emission, 3 G for each HOL kernel run. No run printed
`Cannot allocate` or an out-of-memory line.

---

## 2. What the generated text assumed, and the exact change

Before the change, the inner-exit simulation split was literal:

```text
{vsteps_keep_tac} {exec} {keep_regs} (1--1) THEN {ghost}
{vsteps_keep_tac} {exec} {keep_regs} (2--{exit_len}) THEN ...
```

and the pre-store state was the literal `s1` (ghost, stability cuts, carrier,
and the conservation close's `@PRE@`). That assumes the decoded store is
simulation step 2.

The change derives the store step from the decoded frame. `src/tools/arith_derive/exit_frame.rs`
(line 125) gains:

```rust
pub fn store_step(&self, sim_start: usize, exit_len: usize) -> Option<usize> {
    let step = self.store_index?.checked_sub(sim_start)?.checked_add(1)?;
    (step >= 1 && step <= exit_len).then_some(step)
}
```

`src/tools/emit.rs:18788-18801` computes the split from that decoded index:

```rust
let store_step = exit_frame
    .as_ref()
    .and_then(|frame| frame.store_step(exit_start0, exit_len))
    .unwrap_or(2);
let pre_store_step = store_step.saturating_sub(1);
let pre_store_state = format!("s{pre_store_step}");
```

and the generated steppers (`emit.rs:18903-18904`) use it:

```text
{vsteps_keep_tac} {exec} {keep_regs} (1--{pre_store_step}) THEN {ghost}
{vsteps_keep_tac} {exec} {keep_regs} ({store_step}--{exit_len}) THEN ...
```

The pre-store state `{pre_store_state}` is threaded through the remainder ghost,
the stability cuts, the carrier's pre-store reads, and the decoded conservation
close (`@PRE@`), whose signature gains `pre_store_state: &str`
(`emit.rs:14812`, `14849`). The template comment is replaced only when
`store_step != 2`, so the historical answers stay byte-identical. No task id,
routine name, register name or variant index is introduced.

**Derived values for the two requested variants** (0-based decoded indices):

| variant | `store_index` | simulation start `body.inner.1 - 1` | `store_step` | `exit_len` | epilogue frame | `pass_transport` |
| --- | --- | --- | --- | --- | --- | --- |
| `schedule_reordering_000` | 35 | 34 | 2 | 6 | `(36, 41)` | derived |
| `schedule_reordering_001` (baseline) | 35 | 34 | 2 | 7 | `(36, 42)` | derived |

So `store_step = 35 - 34 + 1 = 2` for both; the split is `(1--1)` / `(2--exit_len)`
in both. The nine differ from the baseline in `exit_len` (6 vs 7, or 5 for 041),
not in the store step.

---

## 3. Emission: all 50 variants, the 41 byte-identical

Emission command (per variant `NNN`):

```
tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --query .bench/xcii464/query/schedule_reordering_NNN.query \
    --theorem BIGNUM_MADD_CORRECT \
    --out .bench/xcii483/answer/schedule_reordering_NNN.generated.answer
```

Summary: 50/50 emitted, 0 refusals. All 50 answers are byte-identical to the
pre-change `.bench/xcii464/answer/` files (50/50 identical; 0 differ), so the 41
previously-emitting answers are unchanged. The change is a no-op on this corpus
because every store is simulation step 2; the new unit test
`the_store_step_is_derived_from_its_decoded_index` exercises a shifted store.

The 41 previously-emitting digests (sha256 of the emitted answer):

| idx | sha256 |
| --- | --- |
| 001 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 002 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 003 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 004 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 005 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 006 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 007 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 008 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 009 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 010 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 011 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 012 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 013 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 014 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 015 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 017 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 018 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 019 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 020 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 021 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 022 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 023 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 024 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 025 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 026 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 027 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 028 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 029 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 030 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 031 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 032 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 033 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 034 | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` |
| 042 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 043 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 044 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 045 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 046 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 047 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 048 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| 049 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |

---

## 4. Kernel command

Each of the nine ran sequentially (one process at a time) with the section 10.4
shape of `research/receipts/xcii474-kernel-variant-checks.md`:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --answer .bench/xcii483/answer/schedule_reordering_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii483/sealed_NNN
```

The re-emitted answers are byte-identical to the answers these runs consumed.
Logs: `.bench/xcii483/logs/sealed_NNN.log`; workdirs:
`.bench/xcii483/sealed_NNN/`. Every kernel `cap.sh` line read `rc=5` (the sealed
unit's tactic exception), with no OOM line; peak RSS per run was ≤ 40 MB because
the proof aborts before the heavy arithmetic.

---

## 5. The nine verdicts: exact residuals

None produced `===CLOSED===` or `===VERDICT=== status=checked`; there is no
`hyp`/`frees`/`axiom_mask` to report because no checked verdict was minted. The
adjudicator rejected each with `TacticException`.

| idx | `exit_len` | `pass_transport` | emitted exit text | kernel exception (verbatim) |
| --- | --- | --- | --- | --- |
| 000 | 6 | derived | `T11.71.3f` decoded close | `EXIT_CONSERVATION_UNCLOSED: post-store conservation` then `Failure("hd")` |
| 016 | 6 | derived | `T11.71.3f` decoded close | `EXIT_CONSERVATION_UNCLOSED: post-store conservation` then `Failure("hd")` |
| 035 | 6 | refused | `T11.72.3d` named residual | `Failure("hd")` |
| 036 | 6 | refused | `T11.72.3d` named residual | `Failure("hd")` |
| 037 | 6 | refused | `T11.72.3d` named residual | `Failed after ... Failure("tryfind")` then `Failure("dest_eq")` |
| 038 | 6 | refused | `T11.72.3d` named residual | `Failed after ... Failure("tryfind")` then `Failure("dest_eq")` |
| 039 | 6 | refused | `T11.72.3d` named residual | `Failed after ... Failure("tryfind")` then `Failure("dest_eq")` |
| 040 | 6 | refused | `T11.72.3d` named residual | `Failed after ... Failure("tryfind")` then `Failure("dest_eq")` |
| 041 | 5 | derived | `T11.71.3f` decoded close | `Failure("tryfind")`, `EXIT_CONSERVATION_UNCLOSED`, then `Failure("dest_eq")` |

### 5.1 Exact subterm (class A: 000, 016, 041)

Instrumenting the 000 capture (removing the `ORELSE` guard and printing the goal
before `MATCH_MP_TAC (ISPECL [...] NESTED_PASS_TRANSPORT)`,
`.bench/xcii483/debug_000/`) shows the conservation goal's carried window is

```text
(2 EXP (64 * i) * 2 EXP 64) *
(2 EXP 64 * val (word_add (read R14 s2) (word (bitval (read CF s2)))) +
             val (word_add (read R14 s2) (word (bitval (read CF s2))))) + ...
```

Both carried words are the **same** term `word_add (read R14 s2)
(word (bitval (read CF s2)))`. The exact failing tactic is the close's

```text
MATCH_MP_TAC (ISPECL
 [ `2 EXP 64` ; `2 EXP (2 * 64)` ; `2 EXP (3 * 64)` ; `2 EXP (64 * i)` ;
   ... ] NESTED_PASS_TRANSPORT)
```

`NESTED_PASS_TRANSPORT` needs two distinct new words `a13b`, `a14b` (premises
`a14 + d1 = a13b + Radix*d2` and `a15 + d2 = a14b`); the goal supplies the same
term for both, so the instantiation cannot match. This is the `Failure("hd")`
caught by the `ORELSE`; the uncaught `hd`/`dest_eq` sees the leftover residual.

For the baseline 001, the same goal is

```text
(2 EXP 64 * val (word_add (read R15 s0) (word (bitval (read CF s3)))) +
             val (word_add (read R14 s0) (word (bitval (read CF s2))))) + ...
```

i.e. two distinct words, because baseline's exit sim (steps 2..7) includes both
`mov r13,r14` and `mov r14,r15`.

### 5.2 Why the two classes arise

The nine reorders move `mov r14,r15` to *after* the outer test (`cmp r10,rdi`):

* 000, 016, 041: `... mov r13,r14; add rsi,8; cmp r10,rdi; mov r14,r15; jb`
  (041 also moves `mov r13,r14` after the test).
* 035–040: `... mov r13,r14; adc r15,0; add rsi,8; cmp r10,rdi; mov r14,r15; jb`
  (the `mov r13,r14` is interleaved between the two zero-`adc` shifts).

The inner-exit epilogue the emitter simulates ends at the outer test. At its final
state `R13 = R14` (both are the post-`adc r14` value); the invariant
`2 EXP (64*(i+1)) * (2 EXP 64*val (read R14 s') + val (read R13 s'))` needs
`R14` to be the promoted `R15`, which is only written after the test. So the
inner-exit cut does not satisfy the invariant at `i+1`.

For 035–040 there is a second, independent schedule dependence: the reorder
interleaves `mov r13,r14` between the store's two zero-`adc` shifts, so
`derive_pass_transport` reports

```text
ROUTE_REASON reason=pass-transport-refused detail=no two adc shifts after the store
```

(`exit-frame ... store=Some(35) shifts=[36, 38]`). With no transport, the
decoded close is not emitted; the `T11.72.3d` named residual (`ALL_TAC`) is, and
the outer proof aborts later with `hd` / `dest_eq`. Fixing the transport's
contiguity assumption would only turn class B into class A (the promotion is
still outside the cut), so it would not close the variants.

### 5.3 Verbatim transcript excerpt (000)

From `.bench/xcii483/logs/sealed_000.log`:

```text
Stepping to state s1
CPU time (user): 0.009393
EXIT_CONSERVATION_UNCLOSED: post-store conservation
Stepping to state s1
...
Stepping to state s4
===TACTIC EXCEPTION===
Failure("hd")
===RESIDUAL===
1 subgoal (1 total)
`forall p m n z x y a b c pc. ...
```

The `.bench/xcii483/debug_000/` capture (guard removed) shows the same exception
arising at the `NESTED_PASS_TRANSPORT` instantiation, with the `CK8GOAL` quoted
in §5.1; the `EXIT_CONSERVATION_UNCLOSED` line is the `ORELSE` catching it.

---

## 6. Validation

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 873 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=3582142 rc=0 ...

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 167 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.94s
cap.sh: group=3583669 rc=0 ...

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.20s
cap.sh: group=3586505 rc=0 ...
```

The new unit test `tools::arith_derive::exit_frame::tests::the_store_step_is_derived_from_its_decoded_index`
covers a frame whose store is at decoded index 2 (simulation step 3), one that
starts at the store (step 1), an out-of-range store, and a store-free frame.

---

## 7. Honest boundary

* **What is established.** (i) The generated inner-exit split and ghost state are
  decoded from `ExitFrame::store_index`, not a fixed "store is step 2"; the
  change is a no-op on the current 50 schedule variants (all store at step 2) and
  is unit-tested on a shifted store. (ii) All 41 previously-emitting answers are
  byte-identical. (iii) The nine failures are **not** the store split; they are
  the carry-promotion placement relative to the outer test, and (for 035–040) the
  interleaved-shift refusal in `derive_pass_transport`.
* **What is not established.** None of the nine closes. The exact residual is
  named above, but closing it requires moving the loop cut (the `ENSURES_WHILE_*`
  test point) so the promotion `mov r14,r15` is inside the epilogue that
  establishes the outer invariant at `i+1`, or a loop invariant phrased without
  the promoted pair. That is a change to the body decomposition / loop-rule
  cut, not to the closing text, and it is not attempted here. No checked verdict
  (`hyp=0`, `frees=0`, mask `1,2,3`) is claimed for any of the nine.
* **Scope.** This is schedule generalisation within the `madd` family; it is not
  independent synthesis. Coverage of the benchmark is unchanged (the same 50
  variants, the same 41 emitting answers). No claim is made without a checked
  kernel verdict, and none of the nine has one.

Artifacts: `.bench/xcii483/answer/` (re-emitted 50), `.bench/xcii483/logs/`
(emission and kernel logs), `.bench/xcii483/sealed_NNN/` (sealed workdirs),
`.bench/xcii483/debug_000/` and `.bench/xcii483/debug_001/` (instrumented
captures). `.bench/` is git-ignored.
