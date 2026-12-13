# XCII.562 — `cmadd`: the exit condition form and the precanon atom (T11.95.14 / T11.94.4)

Task: with the exit identity-routed (XCII.537), fix the exit simulation's condition
form, step `jne` / `adc $0,r11` / `mov r11,rax`, unfold `lowdigits`/`highdigits`,
and kernel-check the real `x86.bignum_cmadd` task/query/object (`max 4` runs,
`tools/cap.sh --timeout 600 6G`, no `MESON`).

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` at HEAD `3b26923`
(not switched, not committed, not pushed). Everything below is derived from the
files, the command output, or the git-ignored artefacts under `.bench/xcii562/`.

**Result in one line:** two defects in the terminal were found and fixed — the
`jne` **condition form** and a **`DIVMOD_UNIQ` atom mismatch** — and the exit
simulation now runs to completion (`Stepping to state s1 / s2 / s3`). The tail's
hard terminal obligation reduces to **one definitional equality**
`read (memory :> bytes (word z,8 * p)) s3 = bignum_from_memory (word z,p) s3`
(closable by `GSYM BIGNUM_FROM_MEMORY_BYTES`), with `read RIP s3 = word (pc + 126)`
and `read RAX s3 = word (bitval carry)` already established. **No**
`===CLOSED===`, no `status=checked`, no verdict: the residual is still **9**
subgoals (the tail exit has not vanished numerically, but the terminal is now a
single definitional goal instead of the whole simulation + arithmetic). The
one-line closing rewrite is emitted but **unverified** — the run cap (4) was
reached. Non-regression holds.

---

## 1. What the previous attempt actually failed on

XCII.541 localised the `Failure("mk_comb: types do not agree")` to "the first
exit step — the untaken `jne`". A backtrace shows that is **not** where it
happens. With `x86_print_log := true` and `Printexc.record_backtrace true`
(run #3, `.bench/xcii562/fix1.diag3b.log`):

```text
PARSE_KIND=OUTER_EQ TM=~read ZF s0 <=> false
...
Stepping to state s1
Failed after (user) CPU time of 1.79999999972e-05: Failure("mk_comb: types do not agree")
DIAG_STEP1: Failure("mk_comb: types do not agree")
Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
Called from X25_prelude_x86.X86_BASIC_STEP_TAC.(fun) in file
  "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/x86.ml", line 4993, characters 22-40
...
```

`x86.ml:4993` is exactly

```text
    let atm = mk_comb(mk_comb(x86_tm,sv),sv') in
```

and `sv = rand w`. The step raises `mk_comb: types do not agree` when the
rightmost argument of the goal being stepped is not an `:x86state` — i.e. when
`X86_STEPS_TAC` (which uses `MAP_EVERY`, applying the step to **every** goal in
the stack) is handed a leftover non-`eventually` subgoal. The leftover is a
`DIVMOD_UNIQ` identity goal:

```text
`bignum_from_memory (word z,p) s0 + 2 EXP (64 * p) * bitval carry = d + c * a`
```

whose `rand` is `d + c * a : num`. So the `mk_comb` seen in XCII.526/537/541 was
a **`NUM_RING` atom-form mismatch inside the terminal's `DIVMOD_UNIQ` proof**,
not the conditional. (The `jne` conditional is a *second*, independent defect;
see §2.)

## 2. Fix A — the `jne` condition form

`jne` decodes to `Condition_NZ`, whose semantics (prelude `condition_semantics`)
is `~read ZF s`. `X86_FORCE_CONDITIONAL_CONV` resolves the branch by rewriting
that condition and then applying `COND_CLAUSES`, which only reduces a **literal**
`if T …` / `if F …`. `mk_rewrites` turns a bare positive fact `read ZF s0` into
the rewrite `read ZF s0 → T`, so the condition `~read ZF s0` becomes `~T`, which
`COND_CLAUSES` does **not** reduce. Asserting the decoded condition atom itself
equal to `F` supplies the rewrite `(~read ZF s0) → F`, which picks the
fall-through (untaken `jne`) branch:

```text
GHOST_INTRO_TAC `carry:bool` `read CF` THEN
REWRITE_TAC(!simulation_precanon_thms) THEN
ENSURES_INIT_TAC "s0" THEN
SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN REWRITE_TAC[NOT_CLAUSES] THEN REFL_TAC; ALL_TAC] THEN
SUBGOAL_THEN `read R11 s0 = word 0` ASSUME_TAC THENL [ASM_REWRITE_TAC[]; ALL_TAC] THEN
...
```

`~read ZF s0 <=> F` type-checks/parses as `(~(read ZF s0)) <=> F`
(`PARSE_KIND=OUTER_EQ` above), and the proof closes from the exit invariant
`read ZF s0 <=> read RDI s0 = word 0` and `read RDI s0 = word 0`. The
`REWRITE_TAC[NOT_CLAUSES]` reduces `~T` to `F` so `REFL_TAC` closes `F = F`.

## 3. Fix B — the `DIVMOD_UNIQ` atom form

`REWRITE_TAC(!simulation_precanon_thms)` includes `BIGNUM_FROM_MEMORY_BYTES`
(`!k a. bignum_from_memory(a,k) = read (memory :> bytes(a,8 * k))`), so the
initial-state hypothesis is in the `read (memory :> bytes …)` form. The
`DIVMOD_UNIQ` identity subgoal was still stated with `bignum_from_memory`; the
`NUM_RING` lemma `bb + nn*cc = dd ==> dd = cc*nn + bb` then instantiated `bb`
with `bignum_from_memory (word z,p) s0`, while the hypothesis had
`read (memory :> bytes (word z,8 * p)) s0`, and `ASM_REWRITE_TAC[]` could not
close it. Aligning the identity's atom to the precanon form before `NUM_RING`:

```text
MATCH_MP_TAC DIVMOD_UNIQ THEN CONJ_TAC THENL
  [ RULE_ASSUM_TAC(REWRITE_RULE[SUB_0]) THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
    MATCH_MP_TAC (NUM_RING `bb + nn * cc = dd ==> dd = cc * nn + bb`) THEN
    ASM_REWRITE_TAC[] ;
    MATCH_ACCEPT_TAC BIGNUM_FROM_MEMORY_BOUND ]
```

Both fixes are in `src/tools/emit.rs` (`cmadd_terminal_exit_tactic`); the emitted
candidate carries `MESON` **0** times.

## 4. The kernel run (run #4, the last of the cap)

Safety gate (`free -g` before the run, available `97` GiB ≥ 40; answer has no
`MESON`; object sha unchanged):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          27          92           0           6          97
$ grep -o MESON .bench/xcii562/fix2.answer | wc -l
0
$ sha256sum .bench/xcii562/fix2.answer
20005b3e71cb875bc9d74222ef511408b8f916d5a7a9cfa812cfa1c14c8ed8ad  .bench/xcii562/fix2.answer
```

Command (fresh workdir):

```text
$ tools/cap.sh --timeout 600 6G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii562/fix2.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 600 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii562/sealed_fix2
```

Manifest digests (`.bench/xcii562/fix2.log`):

```text
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd.o sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii522/cmadd.statement.txt sha256=662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
expected_statement_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
expected_object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cmadd.ml reachable=no read=no
answer=.../fix2.answer sha256=20005b3e71cb875bc9d74222ef511408b8f916d5a7a9cfa812cfa1c14c8ed8ad
```

Decisive output tail (`.bench/xcii562/fix2.log`), verbatim:

```text
Translating certificate to HOL inferences
Stepping to state s1
CPU time (user): 0.006354
Stepping to state s2
CPU time (user): 0.013474
Stepping to state s3
CPU time (user): 0.005782
===RESIDUAL===
9 subgoals (9 total)
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2300535 rc=5 sampled_group_peak_rss_kb=39784 max_process_vmhwm_kb=6188
```

No `CMADD_TERMINAL_FAIL` (the terminal tactic did not raise); no `===CLOSED===`,
no `status=checked`, no `hyp`/`frees`/`axiom_mask` (`MissingVerdict`). Kernel
`rc=0`, the `6G`/`600 s` cap did not fire, peak `max_process_vmhwm_kb=6188`
(≈ 0.006 GiB).

## 5. The residual per obligation

The tail exit `ensures` (pre `pc+117` → post `pc+126`) is **gone** from the
residual: the one residual the terminal leaves is the definitional equality, with
the postcondition's RIP and accumulator already discharged:

```text
 32 [`read RAX s3 = word (bitval carry)`]
 33 [`read RIP s3 = word (pc + 126)`]

`read (memory :> bytes (word z,8 * p)) s3 = bignum_from_memory (word z,p) s3`
```

This is exactly the reverse of `BIGNUM_FROM_MEMORY_BYTES` at `a = word z`,
`k = p`, state `s3`; `REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES]` on it yields
`bignum_from_memory (word z,p) s3 = bignum_from_memory (word z,p) s3`. That
one-line rewrite is the only remaining terminal step; it is emitted in no run
here (cap reached) and is therefore **unverified**.

The nine residual goals (goal terms, `.bench/xcii562/fix2.log`):

| # | term | identity |
|---|------|----------|
| 1 | `read (memory :> bytes (word z,8*p)) s3 = bignum_from_memory (word z,p) s3` | **tail exit (terminal; one definitional equality)** |
| 2 | `forall i.` | tail back edge |
| 3 | `forall i.` | tail preservation |
| 4 | `ensures x86` (`pc+78 → pc+107`) | tail initialisation |
| 5 | `0 < p - MIN p n - 1` | tail boundary case |
| 6 | `forall i.` | principal back edge |
| 7 | `forall i.` | principal preservation |
| 8 | `ensures x86` (`pc+1 → pc+45`) | principal initialisation |
| 9 | `ensures x86` (`pc+1 → pc+126`) | `MIN p n = 1` case |

So the terminal obligation's residual is strictly smaller (one definitional
equality, with RIP/RAX supplied), but the **overall** subgoal count is unchanged
at 9 because that equality replaces the former whole-`ensures` terminal goal.

## 6. Non-regression

Standard `madd`, byte-identical (`ac6c4c0e…`, 169177 B):

```text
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

```text
$ tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 .bench/xcii562/sweep.json
cap.sh: group=2304075 rc=0 sampled_group_peak_rss_kb=37120 max_process_vmhwm_kb=22612
$ cmp -s .bench/xcii562/sweep.json .bench/xcii521/sweep.json && echo SWEEP_IDENTICAL_TO_XCII521
SWEEP_IDENTICAL_TO_XCII521
```

Test suites and lints (all `8G`-capped, sequential):

```text
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 964 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.78s
```

The live cmadd test (`tests/tools_arith_derive.rs`) now also asserts the two
fixes: `SUBGOAL_THEN `~read ZF s0 <=> F` ASSUME_TAC` and
`REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_MP_TAC (NUM_RING`, in addition
to the existing routing / no-`MESON` assertions.

## 7. Files and git state

```text
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
```

Changed (allowed writes only):

* `src/tools/emit.rs` — `cmadd_terminal_exit_tactic`: assert the exit branch
  condition as `~read ZF s0 <=> F` (Fix A), and take the `DIVMOD_UNIQ` identity
  in the precanon bytes atom with `REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]`
  (Fix B).
* `tests/tools_arith_derive.rs` — regression assertions for both fixes.

Not touched: `TODO.md`, `pass_close.rs` mathematical text, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, `proofs/**`. No branch
switch, no commit, no push.

Artifacts (git-ignored): `.bench/xcii562/fix2.answer` (the run-#4 candidate),
`.bench/xcii562/fix2.log` and `.bench/xcii562/sealed_fix2/` (the run),
`.bench/xcii562/fix1.diag3b.log` (the backtrace run), `.bench/xcii562/diag1*`,
`.bench/xcii562/sweep.json`.

## 8. Honest boundary

* **Established:** the previous `mk_comb` was a `NUM_RING` atom-form mismatch
  inside the terminal's `DIVMOD_UNIQ` proof (backtrace at `mk_comb(x86_tm,sv)`,
  leftover goal `bignum_from_memory … = d + c*a`), not the `jne`; both defects
  are fixed; the exit simulation now completes (`Stepping to state s1/s2/s3`);
  the terminal leaves exactly one definitional equality with RIP and RAX already
  in the hypotheses; the emitted answer has no `MESON`; non-regression is clean.
* **Not established:** no `===CLOSED===`, no verdict. The terminal is one
  definitional equality short (`GSYM BIGNUM_FROM_MEMORY_BYTES`); that rewrite is
  emitted in no verified run because the 4-run cap was reached. The other eight
  residuals (tail/principal induction premises, boundaries, and the `MIN p n = 1`
  case) are untouched by this task.
* **Capped:** run #4 is the last of the `max 4` kernel runs; it ran at `6G` /
  `600 s`, kernel `rc=0`, peak ≈ 0.006 GiB, no timeout. `free -g` before the run:
  97 GiB available (≥ 40). Run #1 was the XCII.541 terminal (old text); run #2
  the condition-only fix; run #3 the backtrace/parse probe; run #4 the two-fix
  candidate above. One capture (the first `mkdiag3`) failed to compile and did
  do **not** execute the kernel.

---

# XCII.562 (follow-up) — the closing `GSYM BIGNUM_FROM_MEMORY_BYTES`

Task: apply the one-line closing rewrite identified above, kernel-check
`x86.bignum_cmadd` (`max 2` runs, `6G`/`600 s`, `MESON` must stay `0`), and
report the subgoal count with either the verdict or the exact remaining goals.
Same repository/branch/HEAD, same allowed writes; nothing committed or pushed.

**Result in one line:** adding `GSYM BIGNUM_FROM_MEMORY_BYTES` to the terminal's
final `ASM_REWRITE_TAC` closes the last definitional equality, so the exit
simulation and its postcondition are **fully discharged** and the residual drops
from **9 to 8** subgoals. No `===CLOSED===`/verdict: the eight remaining goals
are the four tail premises, three principal premises and the `MIN p n = 1` case
(listed exactly below), all outside this terminal's scope. One kernel run was
used (of the allowed two).

## A.1 The one-line change

`src/tools/emit.rs`, `cmadd_terminal_exit_tactic`, final step:

```text
            RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN \
            ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]) g \
```

`BIGNUM_FROM_MEMORY_BYTES` is `!k a. bignum_from_memory(a,k) = read (memory :> bytes(a,8 * k))`;
`GSYM` rewrites the residual `read (memory :> bytes (word z,8 * p)) s3` back to
`bignum_from_memory (word z,p) s3`, leaving reflexivity. The live cmadd test now
also asserts `ASM_REWRITE_TAC[lowdigits; highdigits; GSYM BIGNUM_FROM_MEMORY_BYTES]`.

The emitted candidate (`MESON` count **0**, 4712 B):

```text
$ grep -o MESON .bench/xcii562/fix3.answer | wc -l
0
$ sha256sum .bench/xcii562/fix3.answer
 ae39b015f9e523b39fed46d3a466796d1d1bb3fe0864ce571adde190263ae974  .bench/xcii562/fix3.answer
```

Exact digests from the manifest (`fix3.log`):

```text
object=.../bignum_cmadd.o sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
statement=.../cmadd.statement.txt sha256=662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
answer=.../fix3.answer sha256=ae39b015f9e523b39fed46d3a466796d1d1bb3fe0864ce571adde190263ae974
```

## A.2 The kernel run (run #1 of 2)

Safety gate: `free -g` available `96` GiB (≥ 40); answer has no `MESON`.

```text
$ tools/cap.sh --timeout 600 6G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii562/fix3.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 600 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii562/sealed_fix3
```

Decisive output (`.bench/xcii562/fix3.log`), verbatim:

```text
Translating certificate to HOL inferences
Stepping to state s1
Stepping to state s2
Stepping to state s3
===RESIDUAL===
8 subgoals (8 total)
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2318230 rc=5 sampled_group_peak_rss_kb=37380 max_process_vmhwm_kb=14312
```

No `CMADD_TERMINAL_FAIL`, no `Failed after`, no `===CLOSED===`,
no `status=checked`/`hyp`/`frees`/`mask` (`MissingVerdict`); kernel `rc=0`, the
`6G`/`600 s` cap did not fire, peak `max_process_vmhwm_kb=14312` (≈ 0.014 GiB).

## A.3 The exact remaining goals (8)

The former tail exit (pre `pc+117` → post `pc+126`) and the definitional equality
`read (memory :> bytes (word z,8*p)) s3 = bignum_from_memory (word z,p) s3` are
**gone** from the residual. The eight remaining (pre → post, decimal; `1=0x1`,
`45=0x2d`, `78=0x4e`, `107=0x6b`, `117=0x75`, `126=0x7e`):

| # | term | pre → post | identity |
|---|------|-----------|----------|
| 1 | `forall i.` | `pc+117` → `pc+107` | tail back edge |
| 2 | `forall i.` | `pc+107` → `pc+117` | tail preservation |
| 3 | `ensures x86` | `pc+78` → `pc+107` | tail initialisation |
| 4 | `0 < p - MIN p n - 1` | — | tail boundary case |
| 5 | `forall i.` | `pc+78` → `pc+45` | principal back edge |
| 6 | `forall i.` | `pc+45` → `pc+78` | principal preservation |
| 7 | `ensures x86` | `pc+1` → `pc+45` | principal initialisation |
| 8 | `ensures x86` | `pc+1` → `pc+126` | `MIN p n = 1` case |

## A.4 Non-regression (verbatim)

* **madd** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  **169177 B**.
* **The four demont emissions** (ARM `emit`, spent manifest
  `.bench/xcii558/spent-arm-demont.json`):
  * `p256` `f9e95c24…` — `cmp` identical to `.bench/xcii552/p256.tactic`.
  * `sm2` `43e574f7…` — `cmp` identical to `.bench/xcii558/sm2.tactic`.
  * `p256k1` `0dd3a816…` — `cmp` identical to `.bench/xcii560/p256k1.tactic`
    (and `.bench/xcii561/p256k1.tactic`).
  * `p521` `eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7` —
    `cmp` identical to the HEAD-captured
    `research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/answer.fed`
    (added by HEAD `3b26923`). The older `.bench/xcii561/p521.tactic`
    (`444b6f21…`) is a stale intermediate and is **not** the current answer.
* **100 sweep answers** byte-identical to `.bench/xcii521/sweep.json`
  (`cmp -s … && echo SWEEP_IDENTICAL_TO_XCII521`).
* **Tests.** `cargo test --offline --lib` → `964 passed; 0 failed`;
  `cargo test --offline --test tools_arith_derive` → `176 passed; 0 failed`
  (the live cmadd test asserts the closing rewrite).
* **Clippy.** `cargo clippy --offline --all-targets -- -D warnings` → rc=0.

## A.5 Files and git state

```text
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii562-cmadd-terminal.md
```

Changed (allowed writes only): `src/tools/emit.rs` (the `GSYM` addition) and
`tests/tools_arith_derive.rs` (the closing-rewrite assertion). Not touched:
`TODO.md`, `pass_close.rs` mathematical text, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, `proofs/**`. No branch
switch, commit or push.

## A.6 Honest boundary

* **Established:** the cmadd terminal — the `jne`/`adc $0,r11`/`mov r11,rax` exit
  simulation, its `DIVMOD_UNIQ` arithmetic, and the final `lowdigits`/`highdigits`
  unfold — is **fully discharged** in a kernel run; the residual is **8**
  subgoals (down from 9), with the exact list above. `MESON` count 0;
  non-regression clean.
* **Not established:** no `===CLOSED===`/verdict — the eight induction/boundary/
  `MIN p n = 1` premises remain open (out of this terminal's scope). No second
  kernel run was needed; run #1 is the only run used.
