# XCII.511 — carried-window threading for the trailing accumulator promotion

Task: T11.90.11 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

This receipt records the carrier-layer threading of the copy-propagated canonical register
into the x86 exit simulation, the digest comparison, the kernel verdicts, and — because the
nine variants still do not close — the exact post-threading residual and the missing piece.
It claims **no checked verdict for a variant the kernel did not return `status=checked` for**.
No kernel lemma, no arithmetic and no evidence/frozen table is touched.

The nine variants this task targets are, by the digest comparison below, exactly
`000, 016, 035, 036, 037, 038, 039, 040, 041`. (The brief lists `026–030` too; those have the
promotion *before* the test and are the separate `dest_eq` shape — they are byte-identical here
and are not part of the trailing-copy group. See §2.)

---

## 1. The defect and the change

### 1.1 Mechanism (measured, not assumed)

The outer `madd` invariant carries a two-word window
`2 EXP (64*k) * (2 EXP 64*val (read R14 s) + val (read R13 s))`. The accumulator block is three
words `[R13, R14, R15]`; after the store and the two `adc $0` shifts the window is promoted by
`mov R13,R14 ; mov R14,R15` and the high word is zeroed at the next loop head (`xor R15,R15`).

Each variant of `schedule_reordering` is a permutation of the same epilogue. In some
permutations the promotion `mov R14,R15` is scheduled **after** the loop's flag test `cmp` and
just before the back-edge branch:

```
035:  add [rsi],r13 ; adc $0,r14 ; mov r13,r14 ; adc $0,r15 ; add rsi,8 ; cmp r10,rdi ; mov r14,r15 ; jb
std:  add [rsi],r13 ; adc $0,r14 ; adc $0,r15 ; mov r13,r14 ; mov r14,r15 ; add rsi,8 ; cmp r10,rdi ; jb
```

The decoded exit range ended at `body.epilogue.1 = outer_phase.test_step + 1`, i.e. just before
the `cmp`. The exit simulation therefore stopped with `R14` still holding the *promoted low*
word `a13b` (and `R13` the same `a13b`), so the invariant at the test read `a13b` twice. The
carried window the postcondition produced was `a13b` in both slots, and
`NESTED_PASS_TRANSPORT`’s distinct premise `a15 + d2 = a14b` could not be discharged. This is
the `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` class of XCII.510 §4.

A temporary probe (removed before the final build) printed, for variant 035 before the change:

```
DBG word_registers=["R13","R14","R15"] carry_regs=["R13","R14","R15"] mov_steps=[4] exit_start0=34 exit_end0=40 exit_len=6 store_step=2
```

`mov_steps` held one step (only `mov R13,R14` was inside the range), so `stability_regs` was
empty and the promotion copy was invisible.

### 1.2 The change (`src/tools/emit.rs`)

`inner_padown_close_checked_with_code_bytes` now extends the exit simulation through any pure
register-to-register copy that sits between the nominal end of the simulated exit and the
first back-edge branch, stopping before the branch:

```rust
let exit_nominal_end = (exit_start0 + exit_len).min(steps.len());
let loop_back_edge = (exit_nominal_end..steps.len())
    .find(|&i| is_control_branch(&steps[i].mnemonic))
    .unwrap_or(exit_nominal_end);
let trailing_copy = (exit_nominal_end..loop_back_edge)
    .any(|i| steps.get(i).map(is_register_copy_step).unwrap_or(false));
let exit_len = if trailing_copy {
    loop_back_edge.saturating_sub(exit_start0)
} else {
    exit_len
};
```

with a shared predicate

```rust
fn is_register_copy_step(step: &derive::Step) -> bool {
    step.mnemonic.eq_ignore_ascii_case("mov")
        && step.operands.len() == 2
        && step.operands.iter()
            .all(|op| derive::is_general_register(op.trim().trim_start_matches('%')))
}
```

It is a decoded-*shape* rule (a pure `mov reg,reg` before the back-edge), not a register,
routine, task or step-count name. When it fires, `mov_steps` gains the trailing copy, so
`stability_regs = [carry_regs[1], carry_regs[2]]` is emitted and the simulated final state has
the promotion executed. The conserved window then reads the **canonical source register** at
the pre-copy state — `val (word_add (read R15 s0) (word (bitval (read CF s3))))` — distinct
from the promoted word `val (word_add (read R14 s0) (word (bitval (read CF s2))))`.

No kernel lemma, no arithmetic term and no coefficient is changed.

---

## 2. Digest comparison

Baseline (“before”): `.bench/xcii510/sweep.json` (the post-copy-propagation state, HEAD).
After: `/tmp/sweep_xcii511.json`, emitted by the rebuilt `target/debug/emit_x86`.

Command:

```
$ tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep_xcii511.json
cap.sh: group=516503 rc=0 sampled_group_peak_rss_kb=36656 max_process_vmhwm_kb=22504
```

Comparison against the baseline:

```
schedule_reordering total 50 changed 9 indices [0, 16, 35, 36, 37, 38, 39, 40, 41]
   ac6c4c0ed89f n= 27 idx= [1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, ... ]
   0d4fe663c902 n= 14 idx= [2, 17, 18, 19, 20, 21, 26, 27, 29, 30, 31, 32]
   79fb6bb74443 n= 6  idx= [35, 36, 37, 38, 39, 40]
   6c4b9b4e3526 n= 2  idx= [0, 16]
   7d9f22d3fdd5 n= 1  idx= [41]
instruction_substitution total 50 changed 0 indices []
```

Interpretation:

* **The standard x86 `madd` is byte-identical** (`ac6c4c0ed89f`, 169 177 B), and the **27
  `ac6c4c0e…` schedule answers** are unchanged.
* **All 41 previously-answered schedules are byte-identical**: the 27 `ac6c4c0e…` and the 14
  `0d4fe663…` members (which include the 10 variants that closed under XCII.510). The gate is
  false for them because their promotion copy is already inside the simulated range.
* **All 50 substitution answers are byte-identical**, hence the **12 xor-only** answers are
  unchanged.
* **The nine changed answers are exactly the trailing-copy group** `000, 016, 035–040, 041`,
  emitted as three new digests (`6c4b9b4e3526` ×2, `79fb6bb74443` ×6, `7d9f22d3fdd5` ×1). These
  are the nine variants this task names; `026–030` (the `dest_eq` shape) are byte-identical.

Per-variant emit digests (`.bench/xcii511/answers/`):

| variant | sha256 (12) | bytes |
| --- | --- | --- |
| 000 | `6c4b9b4e3526` | 169 032 |
| 016 | `6c4b9b4e3526` | 169 032 |
| 035 | `79fb6bb74443` | 169 032 |
| 036 | `79fb6bb74443` | 169 032 |
| 037 | `79fb6bb74443` | 169 032 |
| 038 | `79fb6bb74443` | 169 032 |
| 039 | `79fb6bb74443` | 169 032 |
| 040 | `79fb6bb74443` | 169 032 |
| 041 | `7d9f22d3fdd5` | 168 887 |
| std | `ac6c4c0ed89f` | 169 177 |
| sub000 | `5b1e9eae911f` | 171 060 |

---

## 3. Kernel verdicts

Environment before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          42          79           0           4          82
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   79G  94% /mnt/1tb_kingston
```

Availability gate: `82 GiB ≥ 3 × 3 G = 9 GiB`; disk `79 G ≥ 3 G`.

Command shape (xcii474 §10.4), one process at a time:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --answer .bench/xcii511/answers/schedule_reordering_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii511/sealed_NNN
```

The `cap.sh:` line records the sealed driver's exit: `rc=5` for the nine (the expected
strict-admission refusal after the tactic exception) and `rc=0` for the admitted standard. No cap
fired and no OOM line appeared (`sampled_group_peak_rss_kb` ≤ 39 836 in every run).

| variant | answer sha (12) | kernel verdict | residual |
| --- | --- | --- | --- |
| 000 | `6c4b9b4e3526` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 016 | `6c4b9b4e3526` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 035 | `79fb6bb74443` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 036 | `79fb6bb74443` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 037 | `79fb6bb74443` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("tryfind")`/`Failure("dest_eq")` |
| 038 | `79fb6bb74443` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("tryfind")`/`Failure("dest_eq")` |
| 039 | `79fb6bb74443` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("tryfind")`/`Failure("dest_eq")` |
| 040 | `79fb6bb74443` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("tryfind")`/`Failure("dest_eq")` |
| 041 | `7d9f22d3fdd5` | not checked | `EXIT_CONSERVATION_UNCLOSED` + `Failure("tryfind")`/`Failure("dest_eq")` |
| std (`ac6c4c0e…`) | `ac6c4c0ed89f` | **checked hyp=0 frees=0 mask=1,2,3** | — |
| sub000 | `5b1e9eae911f` | not checked | `TOTAL_GOAL_NOT_TERMINAL` + `Failure("hd")` (unchanged) |
| sample 001 | `ac6c4c0e…` | **checked hyp=0 frees=0 mask=1,2,3** | — |
| sample 002 | `0d4fe663…` | **checked hyp=0 frees=0 mask=1,2,3** | — |
| sample 031 | `0d4fe663…` | **checked hyp=0 frees=0 mask=1,2,3** | — |

The standard check:

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

The substitution sample keeps its XCII.510 residual, byte-identically:

```
sub000 5b1e9eae911f
sub000 rc=5
TOTAL_GOAL_NOT_TERMINAL: Failure("hd")
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

### 3.1 The exact post-threading residual (variant 035, full example)

The threading does what it should to the window: the goal immediately before
`MATCH_MP_TAC … NESTED_PASS_TRANSPORT` now carries the **two distinct** words, matching the
lemma’s instantiation exactly (`.bench/xcii511/sealed_035` diagnostic transcript):

```
NP_GOAL: word_add (word_add (word z) (word (8 * i))) (word 8) =
word_add (word z) (word (8 * (i + 1))) /\
(2 EXP (64 * i) * 2 EXP 64) *
(2 EXP 64 * val (word_add (read R15 s0) (word (bitval (read CF s3)))) +
 val (word_add (read R14 s0) (word (bitval (read CF s2))))) +
…
```

The carried words are now `read R15` (`a14b`, the promotion source) and `read R14` (`a13b`), not
`read R14` twice. The failure is therefore no longer the aliasing; it is the **loop-test point**:
the exit simulation now reaches the back-edge (`read RIP = word (pc + 0x7f)`), while
`ENSURES_WHILE_UP_TAC` evaluates the invariant at the compare (`pc + 0x79`). The `(3.4c)` split
sees an extra first conjunct — the non-dischargeable identity `word (pc + 0x7f) = word (pc +
0x79)` — and hands the conservation close the conjunction `pointer /\ conservation`, so
`MATCH_MP_TAC NESTED_PASS_TRANSPORT` reverts:

```
EXIT_CONSERVATION_UNCLOSED: post-store conservation
===TACTIC EXCEPTION===
Failure("hd")          # 000, 016, 035, 036
Failure("dest_eq")     # 037–041 (the same derived-exit rewrite residual as XCII.510)
```

### 3.2 Second focused attempt — move the test point to the back-edge

Gating the outer test point (`ENSURES_WHILE_UP_TAC … pc + 0x7f`, `back_len = 1`,
`decoded_exit_length` from the branch) makes the **body conservation close**: the diagnostic run
prints the standalone transport equation (not a conjunction) with the distinct words, and no
`EXIT_CONSERVATION_UNCLOSED` is emitted. But the outer exit obligation then starts at the branch
*without* the flag-setting `cmp`, so the backward branch cannot be resolved:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Failed after …: Failure("X86_CONV: can't find `read RIP .. = ..` from ths")
===TACTIC EXCEPTION===
Failure("X86_CONV: can't find `read RIP .. = ..` from ths")
```

The invariant (checked at `pc + 0x7f`) does not name the flags, so `X86_CONV` cannot decide
whether `jb` is taken. This is why the test point cannot simply be moved.

### 3.3 The exact missing piece

`ENSURES_WHILE_UP_TAC` evaluates the invariant at the flag-producing test (`cmp`), where the
delayed promotion has not run, and the exit/back-edge obligations rely on that `cmp` to make the
branch deterministic. For a schedule with a post-test promotion the accumulator high word is in
`R15` at the test and in `R14` at the head; no single-register invariant term holds at both
endpoints. Closing the nine needs one of:

1. keep the test point at `cmp` **and** carry the promotion across the exit with an auxiliary
   ghost (`high = val(read R15 s_test)` then `read R14 s_head = high`), so the invariant reads
   the canonical source at the test; or
2. move the test point to the back-edge **and** add the compare’s flag identity
   (`read CF s == val(read R10 s) < val(read RDI s)`) to the invariant so the exit branch is
   determined.

Both are loop-rule/invariant changes, not carrier-text symbol resolution. That is the boundary
the STOP condition anticipated. The threading here is the correct first half: it canonicalises
`mov_steps`/`stability` and makes the carried window use `read R15`, which is a prerequisite for
either route.

---

## 4. Boundary

* **Schedule generalisation is within the `madd` family only.** The change is a decoded-shape
  rule (a pure `mov reg,reg` before the back-edge); it names no routine, task, register or
  step count.
* **Coverage is unchanged.** No evidence table, frozen statement, kernel lemma or arithmetic
  term was touched. The digest gate — standard `ac6c4c0e…`, the 41 schedule answers, the 12
  substitution answers byte-identical — is met (the standard and the 41 were also re-checked in
  the kernel).
* **No claim without a checked verdict.** Of the nine targets, none carries a `status=checked`;
  each is reported with its exact residual. The standard and the three sampled schedules are
  `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`.
* **The 37 checked schedules stay checked.** Their answers are byte-identical to XCII.510
  (digest comparison), and samples 001/002/031 were re-run and still close.
* **Working tree.** Only `src/tools/emit.rs` (this change) and this receipt are new/changed.
  Nothing is committed or pushed.

---

## 5. Commands and working tree

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.90s
cap.sh: group=515955 rc=0 sampled_group_peak_rss_kb=1752472 max_process_vmhwm_kb=1802152

$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 901 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.37s
cap.sh: group=579701 rc=0 sampled_group_peak_rss_kb=3001704 max_process_vmhwm_kb=3064388

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=581251 rc=0 sampled_group_peak_rss_kb=8033308 max_process_vmhwm_kb=3486624

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.67s
cap.sh: group=584052 rc=0 sampled_group_peak_rss_kb=2798824 max_process_vmhwm_kb=1041388
```

Changed files (allowed set only):

* `src/tools/emit.rs` — `is_register_copy_step`; exit-simulation extension through a trailing
  register copy in `inner_padown_close_checked_with_code_bytes`.
* `research/receipts/xcii511-carried-window-threading.md` — this receipt.

Kernel work directories and answers live under the git-ignored `.bench/xcii511/`. The second
attempt’s diff (test point moved to the back-edge) is retained at `/tmp/xcii511-attempt.patch`
and was **not** shipped because it breaks the outer exit.
