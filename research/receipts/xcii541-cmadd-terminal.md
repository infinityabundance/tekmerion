# XCII.541 — `cmadd`: stage the terminal step on the routed tail exit (T11.91.5)

Task: with the exit already identity-routed (XCII.537), make `CMADD_TERMINAL`
(or only what it needs) available to the generated proof, emit the terminal step
on the routed **exit** obligation, and attempt **one** capped kernel run.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed). Everything below is derived from the files, the command
output, or the git-ignored artefacts under `.bench/xcii540/`.

**Result in one line:** the terminal step is **emitted inline** on the tail's
`Exit` premise (identity-routed, fifth branch) using `DIVMOD_UNIQ` +
`BIGNUM_FROM_MEMORY_BOUND`, with no change to the sealed load path and no
`MESON`; the single capped kernel run **failed at runtime** with
`CMADD_TERMINAL_FAIL: Failure("mk_comb: types do not agree")` and the fail-closed
wrapper reverted the branch, leaving the **same 9 residual subgoals**. No close,
no verdict. The one-attempt rule was honoured; no retry was run.

---

## 1. Choice: inline arithmetic, not the `CMADD_TERMINAL` module

The task offered two routes. I chose the **inline** route.

* **Module route (rejected):** compile `tools/cmadd_principal_check.ml` into an
  approved module and load it with `tools/sealed_capture.sh --extra-module`.
  That script does `needs "Library/words.ml"` and proves nine helper theorems
  (`CMADD_DIVMOD`, `CMADD_STEP_ALG`, `CMADD_FOLD_GENERAL`, `CMADD_PRINCIPAL`,
  `CMADD_TAIL`, `CMADD_MASKED_SUM`, `CMADD_RHS_SPLIT`, `CMADD_TOTAL_FOLD`,
  `CMADD_TERMINAL`). Linked through `open Module`, that adds the whole
  `words.ml` background and all nine theorems to the sealed unit's load path —
  a material change to what the sealed environment carries, for one terminal
  arithmetic step.
* **Inline route (chosen):** the terminal arithmetic needs only `DIVMOD_UNIQ`
  and a digit-sum bound; both are already on the sealed load path through
  `x25_prelude_x86` (`.bench/xcii34/gen/x25_prelude_x86.ml` defines
  `DIGITSUM_BOUND` at line 8068 and uses/defines `DIVMOD_UNIQ`; the bound used
  is the prelude's `BIGNUM_FROM_MEMORY_BOUND`, itself proved from
  `DIGITSUM_BOUND`). `BIGNUM_FROM_MEMORY_BYTES`, `lowdigits`, `highdigits`,
  `bitval`, `WORD_ADD_0` and `NUM_RING` are likewise on that path. So the
  terminal is emitted as raw tactic text and the sealed load path is unchanged.

## 2. What the emitter now produces

`src/tools/emit.rs`, `cmadd_exit_obligation_tactic`:

* The tail invariant gains two carried facts so the exit premise is
  self-contained: the terminal register is zero after the tail's first store
  (`read R11 s = word 0`), and the `dec`/`jne` test leaves `ZF` reflecting the
  decremented counter (`read ZF s <=> (read RDI s = word 0)`). The paired
  `p /\ q` body shape is preserved (`dest_conj` splits the last conjunct as `q`).
* A new `cmadd_terminal_exit_tactic` is routed **by identity** to the tail's
  `Exit` obligation (fifth branch), not to the last positional `ALL_TAC`.
* It is wrapped fail-closed as `CMADD_TERMINAL_FAIL`, so a refused terminal
  reverts to the untouched exit premise.

Emitted candidate: `.bench/xcii537/cmadd.term.answer`,
sha256 `6b1751beb21ff1ea2a671e52fdc01470ab07120b8954994e10d15b8bb9a71d57`,
4587 B, `grep -o MESON | wc -l` = **0**.

Tail branch list (identity-routed terminal is the fifth/`Exit` slot):

```text
ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75` `…tail invariant + R11=0 + ZF…`
THEN REPEAT CONJ_TAC THENL
  [ ALL_TAC ; ALL_TAC ; ALL_TAC ; ALL_TAC ; <terminal> ]
```

The emitted terminal step, verbatim:

```text
(fun g -> try (GHOST_INTRO_TAC `carry:bool` `read CF` THEN REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN SUBGOAL_THEN `read ZF s0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `read R11 s0 = word 0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN SUBGOAL_THEN `(d + c * a) DIV (2 EXP (64 * p)) = bitval carry /\ (d + c * a) MOD (2 EXP (64 * p)) = bignum_from_memory (word z,p) s0` STRIP_ASSUME_TAC THENL [ MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL [ RULE_ASSUM_TAC(REWRITE_RULE[SUB_0]) THEN MATCH_MP_TAC (NUM_RING `bb + nn * cc = dd ==> dd = cc * nn + bb`) THEN ASM_REWRITE_TAC[] ; MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ] ; ALL_TAC ] THEN RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]) THEN X86_STEPS_TAC BIGNUM_CMADD_EXEC (1--3) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN ASM_REWRITE_TAC[lowdigits; highdigits]) g with e -> (print_string ("CMADD_TERMINAL_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))
```

The arithmetic is the intended inlined `DIGITSUM_BOUND + DIVMOD_UNIQ`: from
`bignum_from_memory (word z,p) s + 2^(64*p) * bitval (read CF s) = d + c*a` and
`bignum_from_memory (word z,p) s < 2^(64*p)`, `DIVMOD_UNIQ` gives the quotient
`(d+c*a) DIV 2^(64*p) = bitval(carry)` and remainder
`(d+c*a) MOD 2^(64*p) = bignum_from_memory (word z,p) s`; unfolding
`lowdigits`/`highdigits` yields the postcondition. The `carry` ghost fixes the
carry value before the exit `adc` overwrites `CF`; `pc + 0x75 → pc + 0x7e` is the
three-instruction exit `jne` (untaken) / `adc $0,r11` / `mov r11,rax`.

## 3. The single capped kernel run

Safety gate before the run:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          24          87           0          13         100
$ grep -o MESON .bench/xcii537/cmadd.term.answer | wc -l
0
$ sha256sum .bench/xcii537/cmadd.term.answer
6b1751beb21ff1ea2a671e52fdc01470ab07120b8954994e10d15b8bb9a71d57  .bench/xcii537/cmadd.term.answer
```

Pre-flight (no kernel): the generated sealed unit typechecked
(`ocamlopt.byte -c sealed.ml` → `COMPILE_OK`), so the tactic is well-formed.

The one kernel execution (`.bench/xcii540/capture.log`):

```
$ tools/cap.sh --timeout 600 6G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii537/cmadd.term.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 600 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii540/sealed
```

Decisive output (`.bench/xcii540/sealed/verdict.transcript`):

```
Translating certificate to HOL inferences
Stepping to state s1
Failed after (user) CPU time of 1.80000000043e-05: Failure("mk_comb: types do not agree")
CMADD_TERMINAL_FAIL: Failure("mk_comb: types do not agree")
===RESIDUAL===
9 subgoals (9 total)
...
===END===
cap.sh: group=4098228 rc=0 sampled_group_peak_rss_kb=307128 max_process_vmhwm_kb=307128
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=4098051 rc=5 sampled_group_peak_rss_kb=39592 max_process_vmhwm_kb=6240
```

Interpretation: the ghost capture and the `DIVMOD_UNIQ`/`NUM_RING` arithmetic
closed (the "Translating certificate" line is that `NUM_RING` proof), then the
**first** exit step — the untaken `jne` at `pc + 117` → `s1` — raised
`Failure("mk_comb: types do not agree")`. The fail-closed wrapper caught it and
left the exit premise untouched, so the residual is identical to XCII.537.

* No `===CLOSED===`, no `status=checked`, no `hyp`/`frees`/`axiom_mask`
  (`MissingVerdict`; adjudicator rejected).
* Kernel rc = 0; the `600 s` / `6G` cap did not fire.
* Peak RSS: kernel process `sampled_group_peak_rss_kb=307128` /
  `max_process_vmhwm_kb=307128` (≈ 0.30 GiB, limit 6G); outer wrapper
  `sampled_group_peak_rss_kb=39592` (≈ 0.04 GiB).
* Duration: `sealed.exe` finished at 09:29:33.70 and the transcript closed at
  09:30:28.73 → **≈ 55 s** wall, well under the cap.

### The exact terminal residual (subgoal 1), verbatim

```
`ensures x86
 (\s.
      bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
      read RIP s = word (pc + 117) /\
      (read RDI s = word 0 /\
       read R10 s = word (p - 0) /\
       read RSI s = word z /\
       read R8 s = word x /\
       read RDX s = word c /\
       read R9 s = word c /\
       bignum_from_memory (word z,p) s +
       2 EXP (64 * (p - 0)) * bitval (read CF s) =
       d + c * a) /\
      read R11 s = word 0 /\
      (read ZF s <=> read RDI s = word 0))
 (\s.
      read RIP s = word (pc + 126) /\
      bignum_from_memory (word z,p) s = lowdigits (d + c * a) p /\
      (n <= p ==> read RAX s = word (highdigits (d + c * a) p)))
 (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
  MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])`
```

### The nine remaining subgoals

Reading each goal's pre/post program counter (decimal; `0x2d=45`, `0x4e=78`,
`0x6b=107`, `0x75=117`, `0x7e=126`):

| # | shape | pre → post | identity |
|---|-------|-----------|----------|
| 1 | `ensures` | `pc+117` → `pc+126` | **tail exit (terminal; templated, failed)** |
| 2 | `forall i` | `pc+117` → `pc+107` | tail back edge |
| 3 | `forall i` | `pc+107` → `pc+117` | tail preservation |
| 4 | `ensures` | `pc+78` → `pc+107` | tail initialisation |
| 5 | `0 < p - MIN p n - 1` | — | tail boundary case |
| 6 | `forall i` | `pc+78` → `pc+45` | principal back edge |
| 7 | `forall i` | `pc+45` → `pc+78` | principal preservation |
| 8 | `ensures` | `pc+1` → `pc+45` | principal initialisation |
| 9 | `ensures` | `pc+1` → `pc+126` | `MIN p n = 1` case |

The terminal is now the templated subgoal 1 (it carries the two extra invariant
facts); the other eight are the unchanged residuals.

## 4. Non-regression

Standard madd, byte-identical (`ac6c4c0e…`, 169177 B):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o --mode answer \
    --out /tmp/madd.final.check
$ sha256sum /tmp/madd.final.check
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.final.check
$ wc -c /tmp/madd.final.check
169177 /tmp/madd.final.check
```

Sweep, all 100 answers byte-identical to `.bench/xcii521/sweep.json`:

```
$ tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 .bench/xcii540/sweep.json
rows 100
$ cmp -s .bench/xcii540/sweep.json .bench/xcii521/sweep.json && echo SWEEP_IDENTICAL_TO_XCII521
SWEEP_IDENTICAL_TO_XCII521
```

Test suites and lints (all `8G`-capped, sequential):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 947 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.66s
```

The live cmadd test now asserts the terminal routing: the tail `THENL` places the
terminal in the fifth (`Exit`) slot (`THENL [ ALL_TAC ; ALL_TAC ; ALL_TAC ;
ALL_TAC ; (fun g -> try`), the answer carries `CMADD_TERMINAL_FAIL`,
`MATCH_MP_TAC DIVMOD_UNIQ`, `MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND`,
`read R11 s = word 0`, `read ZF s <=> (read RDI s = word 0)`, and zero `MESON`.

## 5. Files and git state

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
```

Changed (allowed writes only):

* `src/tools/emit.rs` — tail invariant gains `read R11 s = word 0` and the
  `ZF <=> RDI = 0` test fact; new `cmadd_terminal_exit_tactic`; the tail `Exit`
  premise is routed the terminal strategy by identity.
* `tests/tools_arith_derive.rs` — asserts the terminal routing, the inlined
  `DIVMOD_UNIQ`/`BIGNUM_FROM_MEMORY_BOUND`, the fail-closed wrapper, and no
  `MESON`.

Not touched: `TODO.md`, `pass_close.rs`, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, `proofs/**`. No branch
switch, no commit, no push.

Artifacts (git-ignored): `.bench/xcii537/cmadd.term.answer` (the candidate),
`.bench/xcii540/capture.log` and `.bench/xcii540/sealed/verdict.transcript` (the
one kernel run), `.bench/xcii540/sweep.json`,
`.bench/xcii540/typecheck/` (the compile-only pre-flight),
`.bench/xcii540/parsecheck/` (the parse-only pre-flight).

## 6. Honest boundary

* **Established:** the terminal step is emitted **inline** on the exit
  obligation, routed **by identity** to the tail's `Exit` premise, using only
  prelude lemmas already on the sealed load path; the sealed load path is
  unchanged; the answer carries no `MESON`; the emitted unit typechecks.
* **Not established:** the terminal does **not** close. The single capped run
  reached the exit premise and failed at the **first** exit step (the untaken
  `jne` at `pc + 117`) with `Failure("mk_comb: types do not agree")`; the
  fail-closed wrapper reverted the branch, so the residual is unchanged at **9**
  subgoals and the adjudicator returned `MissingVerdict`. No `===CLOSED===`.
* **Why it is not a load-path refusal:** the failure is a runtime tactic defect
  inside the exit simulation, not a missing lemma. The `DIVMOD_UNIQ` arithmetic
  itself closed (the `NUM_RING` certificate ran); the failing tactic is the
  three-instruction `X86_STEPS_TAC` at the test. The one-attempt rule forbids a
  retry, so the exact cause is not localised further.
* **What a next attempt would need (not done here):** localise
  `mk_comb: types do not agree` in the `jne` step — most plausibly the
  `read ZF s0` condition form or the `GHOST_INTRO_TAC` of `read CF` interacting
  with the decoder's `X86_FORCE_CONDITIONAL_CONV`; the madd exit precedent
  asserts the untaken branch condition as a bare flag fact (`~read CF s0`) and
  ghosts an `int64` register, so replacing the bool `carry` ghost with the
  arithmetic value, or re-asserting the branch as the decoder expects, is the
  next probe. The alternative module route (`CMADD_TERMINAL` via
  `--extra-module`) would discharge the arithmetic abstractly but changes the
  sealed load path materially, which is why it was not chosen.
* **Capped:** the one execution ran at `6G` / `600 s`, kernel rc = 0, peak
  ≈ 0.30 GiB, ≈ 55 s, no timeout, and was **not** retried. `free -g` before the
  run: 100 GiB available (≥ 40 required).
