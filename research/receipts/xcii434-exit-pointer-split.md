# XCII.434 — the non-zero x86 exit: pointer successor split (T11.71.3d)

**Status. Partial, fail-closed, fallback rung reached (second disjunct).** The
non-zero x86 exit residual is reduced from the conjunction
`pointer-successor /\ post-store-conservation` to the post-store conservation
alone.  The pointer conjunct is discharged by the already-derived
`MADD_POINTER_SUCCESSOR`; the conservation is left as an explicit, named
residual (not swallowed by a bare `TRY`).  The residual count stays **2** (exit
conservation + inner-body accumulator), so the first fallback disjunct
(2 → 1) is **not** reached.  No `CheckedVerdict` landed; nothing is claimed
closed.

The full closure of residual 1 is blocked by a missing fact, not by the tactic
plumbing: the decoded exit carries a **three-word** window, while the two
available conservation lemmas are two-word (`STORE_FRAME_CONSERVATION`) or
require a top-word no-wrap premise (`NESTED_PASS_TRANSPORT`,
`a15 + d2 = a14b`) that the current hypotheses do not contain.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          23           0          64          87
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

One HOL process at a time.  Available memory stayed above `3 × 12G` at every
start.  The stamped kernel `.bench/hol-light-stamp3`, the x86 library
`.bench/xcii34/gen`, the frozen statement `.bench/xcii339/x86madd/query.txt` and
the object `.bench/s2n-bignum/x86/generic/bignum_madd.o` were reused.  Cargo, the
emitters and the tests ran under `tools/cap.sh 8G`; the sealed unit and the
kernel library check under `tools/cap.sh 12G`.  **No cap fired.**  Artefacts
were written only under `.bench/xcii434/` (git-ignored).

HOL invocations used: **2** — one sealed capture and one kernel-library check.

## 2. Build and reproduce

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86 --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.82s
cap.sh: group=1428772 rc=0 sampled_group_peak_rss_kb=1827432 max_process_vmhwm_kb=1837824

$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii434/x86.cand.answer
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=72829 outer_composed=true summed=["RBX"]
wrote .bench/xcii434/x86.cand.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=112981
cap.sh: group=1429230 rc=0 sampled_group_peak_rss_kb=136772 max_process_vmhwm_kb=137660

$ sha256sum .bench/xcii434/x86.cand.answer
3f15a7bd40647eea46472aaa57ca55a70b8b8291e0919b576476cc629c86fbcf  .bench/xcii434/x86.cand.answer
```

The answer dropped from XCII.433's `0d663ff0…` / 128973 B to `3f15a7bd…` /
112981 B.  The size drop is exactly the (never-closing) x86 exit conservation
attempt: the `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` + `NESTED_CONSERVATION`
carrier text is no longer emitted on the non-zero x86 path.  The zero-trip
store-frame close is unchanged and still emitted.

## 3. What changed

Two source edits, both x86-only in effect (the ARM path takes the unchanged
`successor.is_none()` branch and the ARM `exit_stability` was already empty):

* `render_derived_exit_tactic_with_carrier_and_successor`: when the derived
  pointer successor exists, the exit is emitted as
  `CONJ_TAC THENL [ REWRITE_TAC[MADD_POINTER_SUCCESSOR]; ALL_TAC ]` instead of
  `CONJ_TAC THENL [ pointer; TRY (conservation) ]`.  The pointer identity is
  closed before anything that can fail, so no later `TRY` can revert it
  (T11.71.4).  The conservation is left as a named residual.
* The exit arithmetic no longer prepends the invariant-register stability cuts.
  `exit_sim` already establishes the decoded first-write cuts
  (`read R14 s2 = read R14 s1`, `read R15 s3 = read R15 s1`); the remaining
  invariant cuts (`read R13 s4 = ...`, the clobbered `read RDX s7 = ...`) are
  not supplied by the kept step equations.  Emitting them left stray equality
  subgoals before the `CONJ_TAC` split; the split then threw on the first
  non-conjunction and the enclosing `TRY` reverted the whole attempt, which is
  why XCII.433's residual 1 still carried the pointer conjunct.

## 4. The sealed run (candidate)

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii434/x86.cand.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii434/sealed1
```

Manifest bindings (verbatim):

```
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd.o sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii434/x86.cand.answer sha256=3f15a7bd40647eea46472aaa57ca55a70b8b8291e0919b576476cc629c86fbcf
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii434/sealed1/answer.fed sha256=3f15a7bd40647eea46472aaa57ca55a70b8b8291e0919b576476cc629c86fbcf
```

`tools/sealed_capture.sh` recompiles and re-runs the fused answer; the fed
answer hash equals the emitted answer hash, so the sealed unit certifies the
current artefact.

The three prelude lemmas still prove with no hypotheses:

```
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
NESTED_PRODUCT_BRIDGE hyps=0 mask=[1,2,3]
```

It measures:

```
===RESIDUAL===
2 subgoals (2 total)
```

**Residual 1 — the post-store conservation alone** (verbatim conclusion; the
pointer conjunct is gone):

```
`2 EXP (64 * (i + 1)) *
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

Its hypotheses still include the two decoded first-write cuts:

```
222 [`read R14 s2 = read R14 s1`]
223 [`read R15 s3 = read R15 s1`]
```

**Residual 2 — the inner-body accumulator** (unchanged, verbatim conclusion):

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
cap.sh: group=1411982 rc=5 sampled_group_peak_rss_kb=39552 max_process_vmhwm_kb=6196
cap.sh: group=1412326 rc=0 sampled_group_peak_rss_kb=474484 max_process_vmhwm_kb=474484
```

(The first cap line is the outer wrapper around `sealed_capture.sh`; the second
is the kernel process recorded inside `sealed1/verdict.transcript`.)

## 5. Why full closure is not reached

The residual's factor is

```
2 EXP 64 * val (word_add (read R15 s0) (word d2)) + val (word_add (read R14 s0) (word d1))
```

which is `NESTED_PASS_TRANSPORT`'s conclusion factor
`Radix*a14b + a13b` with `a14b = val (word_add (read R15 s0) (word d2))` and
`a13b = val (word_add (read R14 s0) (word d1))`.  Two obstructions remain, both
facts, not plumbing:

* **The two-word lemma cannot take the third word.**  `STORE_FRAME_CONSERVATION`
  concludes `(W*B)*(B*d2 + a13b) + ms + B3*Cc = c + Si`.  Matching the residual
  forces `d2 = a14b`, and its premise `h0 + d1 = a13b + B*d2` then reads
  `val (read R14 s0) + d1 = a13b + B*a14b`, which holds only when
  `read R15 s0 = word 0`.  That is not a hypothesis (the console shows no
  `read R15 s0` equation, only `read R15 s1 = read R15 s0`).
* **The three-word transport needs a no-wrap premise.**  `NESTED_PASS_TRANSPORT`
  has `a15 + d2 = a14b` as a plain `num` equality.  With the decoded word
  semantics `a14b = (a15 + d2) MOD B`, the premise additionally needs
  `val (read R15 s0) + d2 < 2 EXP 64` (no top-word carry).  The hypotheses give
  the opposite-direction flag only (`read CF s4 <=> 2 EXP 64 <= val (read R15 s0) + 0 + d2`),
  and the inner zero-overflow condition (`!t. t < extent ==> c4 t = 0`) concerns
  the product window, not the exit `adc r15,0`.

Closing residual 1 therefore requires either a top-word carry channel in the
transport lemma (the old `final_arith`/`EXIT_CARRY_S` route used
`EQUAL_FROM_CONGRUENT_REAL` and `carry_s7` for exactly this) or a no-wrap fact
derived from the statement's bound.  Neither is added here; this is the honest
stopping point, not a reframed null.

The residual is now strictly smaller: it is the conservation equation alone,
with the pointer identity discharged and no `eventually`, `MAYCHANGE` or
reverted conjunction.

## 6. Controls (no regression)

ARM byte-identity (the changed branch is gated on the derived pointer successor
and the ARM `exit_stability` was already empty):

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii434/arm.answer
wrote .bench/xcii434/arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=1429303 rc=0 sampled_group_peak_rss_kb=137848 max_process_vmhwm_kb=138732
$ sha256sum .bench/xcii434/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii434/arm.answer
$ wc -c .bench/xcii434/arm.answer
123568 .bench/xcii434/arm.answer
```

Library tests (862, unchanged):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 862 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=1429344 rc=0 sampled_group_peak_rss_kb=2917332 max_process_vmhwm_kb=3000028
```

x86/ARM integration test (the test pins the ARM sha and the pointer-successor
emission):

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged ... ok
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.55s
cap.sh: group=1420649 rc=0 sampled_group_peak_rss_kb=5446396 max_process_vmhwm_kb=3625220
```

Kernel library (no drift):

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1423403 rc=0 sampled_group_peak_rss_kb=44000 max_process_vmhwm_kb=6200
```

## 7. Repository state

```
$ git status --short
 M src/tools/emit.rs
$ git diff --stat
 src/tools/emit.rs | 51 ++++++++++++++++++++++++++++-----------------------
 1 file changed, 28 insertions(+), 23 deletions(-)
$ tools/receipt_state.sh
base=a5fcd0cff0d5eb61668f07b6a5d7f15afd51c5fb branch=staging remote=a5fcd0cff0d5eb61668f07b6a5d7f15afd51c5fb worktree=dirty
```

Only `src/tools/emit.rs` changed (plus this receipt).  No `TODO.md`,
`CLAIMS.md`, `research/axis-a/**`, `tools/*.ml`, `positional.rs`, `hand_choices`
or construction record was edited; the kernel library and ARM output are
unchanged.  Nothing was committed or pushed.

## 8. What is claimed

* **Claimed:** the non-zero x86 exit's pointer-successor conjunct is discharged
  by `MADD_POINTER_SUCCESSOR` before anything that can fail; residual 1 is now
  the post-store conservation alone (strictly smaller than XCII.433's
  `pointer /\ conservation`); the residual count is 2 (exit conservation +
  accumulator); the decoded first-write cuts remain hypotheses 222/223; the
  seeded candidate is `3f15a7bd…` / 112981 B and the sealed manifest binds the
  fed answer to that hash; `NESTED_PASS_TRANSPORT`, `NESTED_PASS_STEP` and
  `NESTED_PRODUCT_BRIDGE` still prove `hyps=0`, mask `[1,2,3]`; ARM is
  byte-identical (`3bee1769…`, 123568 B); 862 library tests, the 33
  `tools_derive` tests and the kernel-library check pass.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, closure of
  residual 1 or residual 2, or a reduction of the residual count 2 → 1.
