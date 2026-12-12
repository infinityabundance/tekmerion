# XCII.526 — `cmadd`: the exact tail/terminal subgoals and a verified zero-trip reduction

Task: T11.89.22 follow-up. Discharge the tail phase and the `CMADD_TERMINAL`
bridge so the emitted `cmadd` candidate closes, or reduce the residual to an
exact named subgoal.

**Result in one line:** the residual is now **named at the machine level**. On
the real task/query/object the emitted candidate leaves the 6 subgoals below,
whose first is the exit obligation = the tail phase + `CMADD_TERMINAL` join. A
verified local tactic **reduces the `MIN p n = 0` zero-trip obligation** from a
full `ensures` goal to the exact arithmetic subgoal
`d = lowdigits (d + c*a) p ∧ (0 ≤ p ⇒ word 0 = word (highdigits (d+c*a) p))`
(transcript below). The attempted complete close (zero-trip arithmetic + tail +
terminal in one emitted tactic) **hit the 2400 s cap** in an `ASM_MESON_TAC`
search and is recorded as `capped`, not retried. **No `===CLOSED===`, no
verdict claimed.** No source file was changed.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed).

---

## 1. Reproduction

Candidate (current binary, unchanged from HEAD):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out /tmp/cmadd.cur.answer
...
ROUTE_REASON reason=cmadd-principal-answer bytes=1074
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=1074 ...
wrote /tmp/cmadd.cur.answer ... bytes=1237
$ sha256sum /tmp/cmadd.cur.answer
8d4fbd9d5aa68b91e0f3a815f3f84ceae2b10ca80afb2af37150e41f49474ebe  /tmp/cmadd.cur.answer
```

Kernel (same OCaml unit/constructor/adjudicator as `tools/sealed_capture.sh`,
CSV gates redirected to the local `.bench/xcii522` rows; transcript
`.bench/xcii526/residual_cur.txt`):

```
$ tools/cap.sh --timeout 2400 12G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer /tmp/cmadd.cur.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir .../.bench/xcii526/sealed_cur
===RESIDUAL===
6 subgoals (6 total)
...
Rejection: MissingVerdict { ... }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

`free -g` before the runs: `125 total, ~48 available` ≥ 3 × 12 G. Every HOL run
was `12G`-capped, `-j1`, one at a time.

---

## 2. The exact 6 subgoals (verbatim, `.bench/xcii526/residual_cur.txt`)

The invariant is applied at `pc + 0x2d` / `pc + 0x4e` with count `MIN p n - 1`.
The six goals are, in order:

1. **exit** (`i = 0`): from `RIP = pc + 0x4e`, `RCX = 0`, `R10 = MIN p n`,
   `RDI = p - MIN p n`, `bignum_from_memory (word z,p) + 2^(64·MIN p n)·r11 =
   d + c·nsum_{j<MIN p n} B^j·bigdigit a j`, to the postcondition at
   `RIP = pc + 0x7e` (`lowdigits`/`highdigits`);

   ```
   `ensures x86
    (\s. bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
         read RIP s = word (pc + 78) /\
         (read RCX s = word 0 /\
          read RDI s = word (p - MIN p n) /\
          read RSI s = word z / read R8 s = word x /\
          read RDX s = word c / read R9 s = word c /\
          read R10 s = word (MIN p n - 0) /\
          bignum_from_memory (word z,p) s +
          2 EXP (64 * (MIN p n - 0)) * val (read R11 s) =
          d + c * nsum {j | j < MIN p n - 0}
                (\j. 2 EXP (64 * j) * bigdigit a j)) /\
         read R10 s = word (MIN p n - 0))
    (\s. read RIP s = word (pc + 126) /\
         bignum_from_memory (word z,p) s = lowdigits (d + c * a) p /\
         (n <= p ==> read RAX s = word (highdigits (d + c * a) p)))
    (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
     MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,, MAYCHANGE [events] ,,
     MAYCHANGE [memory :> bignum (word z,p)])`
   ```

2. **step** `0 < i < MIN p n - 1`: `pc+0x4e` at counter `i` → `pc+0x2d` at `i`.
3. **back edge** `0 ≤ i < MIN p n - 1`: `pc+0x2d` at `i+1` → `pc+0x4e` at `i`.
4. **initial**: `pc+1` → `pc+0x2d` with `RCX = MIN p n - 1`.
5. **hightail** `MIN p n = 1`: `pc+1` → postcondition.
6. **zero trip** `MIN p n = 0`: `pc+1` → postcondition.

Of these, 1 is the tail + `CMADD_TERMINAL` residual; 5 and 6 are the small
cases. Subgoals 2–4 are the principal-loop induction.

---

## 3. Verified reduction of the zero-trip subgoal

`.bench/xcii526/probe_zero4.answer` (sha256
`9c5ba92b38c231f7dafffef7d91951c18b8f0cf8d284cf74de332d5a95d85c1a`) is the
emitted candidate with the `MIN p n = 0` branch replaced by

```
ASM_CASES_TAC `n = 0` THENL [
  UNDISCH_THEN `n = 0` SUBST_ALL_TAC THEN
  REWRITE_TAC(!simulation_precanon_thms) THEN
  ENSURES_INIT_TAC "s0" THEN
  X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--6) THEN
  SUBGOAL_THEN
    `(if p < 0 then (word p:int64) else word 0) = word 0`
    (fun th -> RULE_ASSUM_TAC(SIMP_RULE[th; VAL_WORD_0]) THEN ALL_TAC)
    THENL [ SIMP_TAC[ARITH_RULE `(p:num < 0) <=> F`] ; ALL_TAC ] THEN
  X86_STEPS_TAC BIGNUM_CMADD_EXEC [7] THEN
  ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN PRINT_GOAL_TAC
; ALL_TAC ]
```

The branch condition after the guard is symbolic
(`if val (if p<0 then word p else word 0) = 0 then pc+0x7b else pc+0x13`);
`p < 0` is false for `num`, so the taken edge is `pc + 0x7b` (the
`mov %r11,%rax` at trimmed `0x7b`), and **7 executed instructions** reach the
statement's exit `pc + 0x7e`. The kernel transcript
`.bench/xcii526/residual_zero4.txt` shows, verbatim, that the `ensures` goal is
reduced to exactly:

```
 29 [`read RAX s7 = word 0`]
 30 [`read RIP s7 = word (pc + 126)`]

`d = lowdigits (d + c * a) p /\
 (0 <= p ==> word 0 = word (highdigits (d + c * a) p))`
```

This is a **strictly smaller named subgoal** than the original zero-trip
`ensures`: with `n = 0` the hypothesis `a = 0` is available, and the goal is the
single digit identity `d = lowdigits d p` plus `highdigits d p = 0`, i.e.
`LOWDIGITS_BIGNUM_FROM_MEMORY` / `HIGHDIGITS_ZERO` at the bound
`BIGNUM_FROM_MEMORY_BOUND`. The analogous `p = 0` branch (with `n ≠ 0`) reduces
to `0 = 0` and `~(n ≤ 0)`, both immediate.

The arithmetic discharge of this reduced goal was **not** completed within the
cap. The attempt that combined it with the branch split used
`ASM_MESON_TAC[BIGNUM_FROM_MEMORY_BOUND]` to obtain `d < 2^(64·p)`; it ran away:

```
$ tools/cap.sh --timeout 2400 12G -- .bench/xcii522/capture.sh ... \
    --answer .bench/xcii526/zero_close5.answer ... 
0..0..1..2..3..7..13..21..37..55..74..140..206..294..425..578..739..1073..1462..2357..3631..5770..8957..13274..19338..32333..52914..90180..219350..389265..734955..2332021..5422542..10081745..41103575..87682674..
cap.sh: TIMEOUT after 2400s; process group 2918368 signalled (TERM then KILL)
cap.sh: group=2918368 rc=124 sampled_group_peak_rss_kb=2867760 max_process_vmhwm_kb=2867760
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=124)
```

Recorded as `capped` with limit `2400 s`; not retried. The fix is to replace
that `ASM_MESON_TAC` by the direct
`MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND` after rewriting the hypothesis with
`GSYM BIGNUM_FROM_MEMORY_BYTES`, which yields the same bound without the search.

---

## 4. The exact remaining exit obligation and next tactic

The exit subgoal (§2.1) is discharged by:

1. `X86_SIM_TAC` from `pc + 0x4e` through `adc r11,0` (trimmed `0x50`) and the
   tail preamble (`test rdi,rdi` `0x54`; `je` `0x57`; `add [z+i],r11` `0x59`;
   `mov r11,0` `0x5d`; `inc r10` `0x63`; `dec rdi` `0x66`; `je` `0x69`) to the
   tail head `pc + 0x6b`;
2. a second `ENSURES_WHILE_PADOWN_TAC` on the tail (head `pc + 0x6b`, test
   `pc + 0x75`, counter `RDI`, count `(p - MIN p n) - 1`) with the summed
   relation over the extra `p - MIN p n` limbs (`sequential-summary index=1
   counter=RDI`, XCII.524);
3. `X86_SIM_TAC` over `adc r11,0; mov rax,r11; pop rbx; ret` (stop at
   `pc + 0x7e` — the statement's exit names the epilogue entry, so the `pop` is
   not executed), then `CMADD_TERMINAL`
   (`nsum_{k<p} B^k s_k = (Σ B^k z_k + c Σ_{k<n} B^k x_k) MOD B^p` and
   `C_p = (…) DIV B^p`) from `tools/cmadd_principal_check.ml`, joined to the
   principal summary by the handoff `mem@MIN → mem@0`, `r11 → r11@0`,
   `c → c0` that the sequential assembly already binds.

The only missing machine-level facts for step 2 are the tail's own loop
induction (a `PADOWN` over `RDI`), structurally identical to the principal
induction already emitted; the arithmetic for steps 1–3 is kernel-checked in
`tools/cmadd_principal_check.ml` (all `hyps=0`, mask `[1;2;3]`).

---

## 5. Non-regression

No source file was changed (see §6), so the binary is the HEAD binary. The
standard madd answer is byte-identical:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/madd.final.check
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.final.check
169177 /tmp/madd.final.check
```

The 150 mutation variants were not re-run because the emitter binary was not
rebuilt; the HEAD binary's XCII.524/525 result (`variants: 150 DIFFS: 0`) still
applies. `cargo test`/`clippy` were not re-run for the same reason (no source
edit); the HEAD tree is the tree those suites passed on.

---

## 6. Files and git state

```
$ git --no-optional-locks status --short
```

(no output — the tree is clean; all artefacts below are git-ignored under
`.bench/xcii526/`)

Evidence (git-ignored):

```
.bench/xcii526/residual_cur.txt       # the 6 subgoals, verbatim
.bench/xcii526/residual_zero4.txt     # verified reduction of the zero trip
.bench/xcii526/probe_zero4.answer     # the reducing tactic (sha256 9c5ba92b…)
.bench/xcii526/zero_close5.answer     # the capped full-close attempt
.bench/xcii526/residual_close5.txt    # the TIMEOUT transcript
```

Not touched: `TODO.md`, `README*`, `CHANGELOG*`, `Cargo.toml`, `Cargo.lock`,
`src/tools/**`, `tests/**`, `tools/cmadd_*.ml`, `research/axis-a/**`,
`.bench/ml_files/**`, `proofs/**`, `.bench/s2n-bignum/**/proofs/**`. No branch
switch, no commit, no push.

---

## 7. Honest boundary

* **Established:** the six kernel subgoals are written down exactly; the exit
  obligation is stated verbatim and its discharging tactic (preamble sim, tail
  `PADOWN`, `CMADD_TERMINAL`) is named; the zero-trip `ensures` is **verified**
  to reduce to the exact arithmetic subgoal
  `d = lowdigits (d+c*a) p ∧ (0≤p ⇒ word 0 = word (highdigits (d+c*a) p))`.
* **Not established:** no close. The tail `PADOWN`, the `CMADD_TOTAL_FOLD` join
  and the terminal arithmetic are not discharged; the zero-trip arithmetic close
  hit the 2400 s cap. No `===CLOSED===`, `status=checked`, or verdict is
  claimed.

---

## 8. Addendum — the zero-trip close integrated and re-checked (orchestrator, 2026-12-12)

Two corrections to §6/§7, recorded here rather than by editing them:

1. **The source was changed after §6 was written.** `src/tools/emit.rs` now carries
   `cmadd_zero_trip_close` and calls it from `cmadd_principal_answer_tactic`, exactly
   as §5's fix proposed: the direct `MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND`
   replaces `ASM_MESON_TAC`, so the `MIN p n = 0` path is discharged by simulation
   plus that single match, with no `MESON` in the emitted text
   (`grep -c MESON /tmp/cmadd.v5.answer` → 0).
2. **The residual is one subgoal smaller.** The emitted candidate is now
   `b7e2ea48c671acdcf59466be44fa29a515ad072c07af7a5e0779fdbcb58e8bcd` (2923 B).
   Re-run at a **6G** cap with a **600 s** timeout (not 12G/2400 s):

   ```
   $ tools/cap.sh --timeout 600 6G -- .bench/xcii522/capture.sh \
       --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
       --statement .bench/xcii522/cmadd.statement.txt \
       --library-dir .bench/xcii34/gen \
       --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
       --answer /tmp/cmadd.v5.answer \
       --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 600
   ===RESIDUAL===
   5 subgoals (5 total)
   sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
   cap.sh: group=3120721 rc=5 sampled_group_peak_rss_kb=39744 max_process_vmhwm_kb=6192
   ```

   So the zero-trip obligation is now discharged by the generated script (6 → 5
   subgoals), in seconds, with a 6G cap and no runaway. The remaining five are the
   exit obligation (tail `PADOWN` + `CMADD_TERMINAL`), the three other principal
   induction premises, and the `MIN p n = 1` case.

**Boundary:** still no `===CLOSED===`, no `status=checked`, no verdict. The
zero-trip arithmetic is discharged; the tail/terminal join is not. Non-regression:
standard `madd` `ac6c4c0e…` (169177 B) and all 100 sweep answers (50 schedule +
50 substitution) byte-identical to `.bench/xcii521/sweep.json`.

---

## 9. Append — single 6G/600 s attempt at the exit obligation (post-OOM)

Safety gate checked before the one run:

* `free -g` available = **89 GiB** (≥ 40 GiB required);
* the candidate text contains `MESON` **0** times;
* source candidate `/tmp/cmadd.v5.answer` sha256
  `b7e2ea48c671acdcf59466be44fa29a515ad072c07af7a5e0779fdbcb58e8bcd` (2923 B);
* exactly **one** attempt, `tools/cap.sh --timeout 600 6G`, no retry.

The attempt replaced the first post-`ASM_ARITH_TAC` `ALL_TAC` of the principal
`PADOWN` with a guarded tail-regime split and a preamble simulation:

```
(fun g -> try
  (REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   ASM_CASES_TAC `p - MIN p n = 0` THENL
     [ ALL_TAC
     ; ASM_CASES_TAC `p - MIN p n = 1` THENL
         [ ALL_TAC
         ; (fun h -> try
               (X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--9) THEN PRINT_GOAL_TAC) h
             with e -> (print_string ("CMADD_EXIT_STEP_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC h)) ] ]) g
  with e -> (print_string ("CMADD_EXIT_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))
```

Verbatim decisive output (`.bench/xcii530/residual_exit.txt`):

```
CMADD_EXIT_STEP_FAIL: Failure("tryfind")
===RESIDUAL===
7 subgoals (7 total)
...
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
cap.sh: group=3166446 rc=0 sampled_group_peak_rss_kb=307584 max_process_vmhwm_kb=307584
cap.sh: group=3166236 rc=5 sampled_group_peak_rss_kb=39624 max_process_vmhwm_kb=6232
```

Kernel rc = 0; no timeout; peak ≈ 0.30 GiB (limit 6G). The attempt did **not**
reach the exit: the first post-`ASM_ARITH_TAC` `ALL_TAC` is the **initial**
principal premise (`read RIP s0 = word (pc + 1)` → `pc + 45`), not the exit. The
`X86_STEPS_TAC (1--9)` preamble simulation failed with `Failure("tryfind")`
because the guard on `p - MIN p n` is symbolic, so each of the three tail
regimes remains as an `eventually` goal from `pc + 1`, e.g. (hyps
`~(p - MIN p n = 0)`, `~(p - MIN p n = 1)`):

```
`eventually x86
 (\s'.
      (bytes_loaded s' (word pc) (BUTLAST bignum_cmadd_tmc) /\
       read RIP s' = word (pc + 45) /\
       read RCX s' = word (MIN p n - 1) /\
       read RDI s' = word (p - MIN p n) /\
       read RSI s' = word z /\ read R8 s' = word x /\
       read RDX s' = word c /\ read R9 s' = word c /\
       read R10 s' = word (MIN p n - (MIN p n - 1)) /\
       bignum_from_memory (word z,p) s' +
       2 EXP (64 * (MIN p n - (MIN p n - 1))) * val (read R11 s') =
       d + c * nsum {j | j < MIN p n - (MIN p n - 1)}
             (\j. 2 EXP (64 * j) * bigdigit a j)) /\
      (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
       MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
       MAYCHANGE [events] ,,
       MAYCHANGE [memory :> bytes (word z,8 * p)])
      s0
      s')
 s0`
```

The exit obligation itself is unchanged (residual #1, `pc + 78` → `pc + 126`):

```
`ensures x86
 (\s. bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
      read RIP s = word (pc + 78) /\
      (read RCX s = word 0 /\ read RDI s = word (p - MIN p n) /\
       read RSI s = word z /\ read R8 s = word x /\
       read RDX s = word c /\ read R9 s = word c /\
       read R10 s = word (MIN p n - 0) /\
       bignum_from_memory (word z,p) s +
       2 EXP (64 * (MIN p n - 0)) * val (read R11 s) =
       d + c * nsum {j | j < MIN p n - 0} (\j. 2 EXP (64 * j) * bigdigit a j)) /\
      read R10 s = word (MIN p n - 0))
 (\s. read RIP s = word (pc + 126) /\
      bignum_from_memory (word z,p) s = lowdigits (d + c * a) p /\
      (n <= p ==> read RAX s = word (highdigits (d + c * a) p)))
 (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
  MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])`
```

**Boundary (negative result):** no `===CLOSED===`, no `status=checked`, no
verdict. The single attempt split the **initial** premise into the three tail
regimes (5 → 7 subgoals) and left the exit untouched; it is therefore not a
reduction. The next attempt must replace the branch that actually carries the
exit (not the first `ALL_TAC`) and resolve the `p - MIN p n` guard with an
explicit `read RIP sN = word (pc + 0x..)` before stepping, exactly as the
zero-trip close did. No second attempt was run.
