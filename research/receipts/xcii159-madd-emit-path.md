# XCII.159 — the `madd` close emits its candidate (T11.29.2 follow-up / T11.26.1)

**Status: `emit --mode answer` now produces the `arm.bignum_madd` tactic instead of
refusing. The emitted artifact is the generated candidate the sealed captures
exercised (XCII.151/152/157): the outer loop rule over the lowered positional
invariant (frame + relation + addend bound) and the inner `P*` recursion, with the
outer initial, back-edge and exit-simulation branches. Captured from the emitter's
own output it leaves exactly **2 subgoals** — the terminal `nsum`/`lowdigits`
arithmetic and the inner `P*` bundle — so it does **not** close; the evaluator is
not run and no judge `OK` is claimed. Six anchors byte-identical, `cargo test
--offline` green (104 suites), clippy `-D warnings` clean, ledger untouched at 253.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          70          47           0           7          55
Swap:            125         124           0

$ free -g                     # before the final capture / test / clippy runs
               total        used        free      shared  buff/cache   available
Mem:             125          81          36           0           7          43
Swap:            125         109          15

$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

Cap = `min(12G, available/3)` = **12G** throughout (55G then 43G available). Every
build/test/capture ran through `tools/cap.sh`, one proof process at a time, no
network, no HOL rebuild (the stamped kernel `.bench/hol-light-stamp3` and the genuine
`.bench/xcii34/gen` prelude were reused). `.bench/` is git-ignored.

---

## 2. The refusal and the wiring

### 2.1 The refusal point

`src/tools/emit.rs::build_short` reaches the `VarArith::Madd` arm, analyses the two
loops, renders the typed relation, the two kernel steps, the outer body and the five
obligations into `message` — then unconditionally returned

```
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd …
```

so `--mode answer` wrote no tactic and the XCII.158 capture reported the complete
artifact's count as `unknown`.

### 2.2 The wiring

New `assemble_madd_candidate` in `src/tools/emit.rs` builds the runnable tactic from
the already-built typed pieces and the decoded plan:

* **statement intro/open** — `generalise_short` over the parsed variables (word
  registers through `W64_GEN_TAC`, `a,b,c,pc` through `X_GEN_TAC`), then
  `NONOVERLAPPING_CLAUSES`, `C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst EXEC`, and the
  `DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC)` destructuring;
* **the decoded `p = 0` split** — `ASM_CASES_TAC \`p:num = 0\`` with the decoded
  early-return branch (`ARM_SIM_TAC EXEC [1]` + `BIGNUM_FROM_MEMORY_TRIVIAL`
  collapse; `m = 0`/`n = 0` follow from `m + n <= 0`);
* **the outer loop rule** — `ENSURES_WHILE_UP_TAC \`p:num\` \`pc + 0x10\` \`pc + 0x84\``
  over `rel.outer_invariant(roles, "k")`, i.e. the register/source frame, the
  memory-summed positional relation, and the **addend bound** `c < 2 EXP (64 * p)`
  that `lower_invariant_at` derives from the destination array's captured entry value
  and declared limb count;
* **the four obligations**, in the rule's order:
  1. outer initial — `rel.outer_initial_obligation`, which re-derives the addend
     bound with `BIGNUM_FROM_MEMORY_BOUND` and rewrites `c` to the loop-head read;
  2. inner `P*` pair — the rule's fresh pass variable `i`, the entry accumulator
     ghosts, then `rel.inner_recursion_lowered`, i.e.
     `ENSURES_WHILE_PADOWN_TAC` over the decoded diagonal
     `(MIN (i + 1) m) - ((i + 1) - n)` with the pair `P /\ Q` (`P` carries the
     accumulator relation and the counter `X10`, `Q` the `ZF <=> p = 0` fact);
  3. outer back edge — the decoded test compare + taken branch
     (`ARM_SIM_TAC EXEC (1--2)`), with the step count from `tail_step - test_step + 1`;
  4. outer exit — `GHOST_INTRO_TAC \`cout:int64\` \`read X6\`` (so the returned-carry
     linkage survives the discarded `mov x0,x6`) then `ARM_SIM_TAC EXEC (1--3)`, with
     the step count from `ret_step - test_step`.

Every offset, register, invariant, bound and step count is read from the parsed
statement, the typed relation and the decoded `LoopPlan`; no string is keyed to the
routine name (the guard test `the_emit_path_uses_the_shared_close` still passes: one
`render_positional_relation(` call, no `BIGNUM_MADD` literal, no `fn madd_*`).

The arm still runs the accumulate contract (`check_rendered_accumulate`) on the
rendered `outer_body` and five-obligation text before returning, so a drift in the
emitted set is still refused. The decoded inner set is `[3;5;6;7]`
(`mul, adds, adcs, adc`).

### 2.3 The branch that is **not** assembled

The terminal `dA`/`dB` naming and the `BRIDGE_POS`/`CARRY_TERM` bridge live in
`PositionalRelation::outer_exit_attachment` / `terminal_bridge` and are **rendered and
cited** by the obligation block, but they are not stitched into the emitted runnable
exit branch. Those renderers are obligation narratives (they carry two alternative
terminal closes and depend on the XCII.153/156/157 lemma library: `SUM_RECOVER`,
`REINDEX`, `DIAG_TRUNC`, `TRUNCEQ`, `BIGPROD`, `CONJ1`, `EXIT_CARRY_S`), which the
answer does not inline. The emitted exit branch therefore stops after the decoded
simulation, leaving the exit arithmetic as an explicit residual (below). This is
recorded as the remaining gap, not hidden: the emitted artifact is the candidate the
captures exercised, not a complete proof.

---

## 3. The emitted artifact

```
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii159/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
ROUTE_REASON reason=madd-answer bytes=3995 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=3995 outer_composed=true summed=["X10"]
wrote …/answer.txt mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=350814
rc=0
```

The **answer** the evaluator would load is the inlined artifact:

```
$ sha256sum …/answer.txt
97880bcf646e19351f63fae4137dd55d9fcce2582e8d6f28b0006f734b153aab  …/answer.txt      (350814 bytes)
```

The bare generated tactic inside it is 3995 bytes,
`sha256=15ed7586c7949c92e5a9ddc4e00592bd37f5dc0a35dbfbbb62ae288d32079338`; it matches
the XCII.151/157 candidate structure (the only difference from `cand157.txt` is the
extra `c0`/`X8` entry ghost, which is unused and inert).

---

## 4. The real capture (`tools/capture_emitted.sh`, XCII.158)

The harness re-runs `emit`, binds the emitted file's SHA, and feeds **that** file into
the stamp3 kernel + genuine prelude (+ the XCII.151 algebra lemmas):

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii159/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --lemmas .bench/xcii151/algebra-lemmas.ml --cap 12G --timeout 1200 \
    --workdir .bench/xcii159/capture_answer
emitted tactic: …/emitted.tactic bytes=350814 sha256=97880bcf646e19351f63fae4137dd55d9fcce2582e8d6f28b0006f734b153aab
=== capture exit rc=0 ===
===RESIDUAL===
2 subgoals (2 total)
EMITTED_SUBGOALS=2
cap.sh: group=3275418 rc=0 sampled_group_peak_rss_kb=188808 max_process_vmhwm_kb=188808
```

No `===TACTIC EXCEPTION===` line; the tactic applies cleanly and leaves **2**
subgoals. The number is bound to the emitted artifact's SHA (`97880bcf…`), not to any
hand-written candidate.

### 4.1 The two residual goals (verbatim)

**(1) The outer-exit arithmetic** (terminal `nsum`/`lowdigits` bridge; conjuncts 1 and
2 of the postcondition), from state `s3` after `cmp; b.lo; mov x0,x6`:

```
`read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
 (m + n <= p
  ==> 2 EXP (64 * p) * val cout + read (memory :> bytes (word z,8 * p)) s3 =
      a * b + c)`
```

with `read X0 s3 = cout`, the invariant
`2 EXP (64*p) * (2 EXP 64*val (read X7 s3) + val cout) + mem = c + S_inline`, and
`read(x,m) = a`, `read(y,n) = b`, `c < 2 EXP (64*p)` in the hypotheses. This is exactly
the goal XCII.156/157 close with `dA`/`dB`, `REINDEX`, `SUM_RECOVER`, `BRIDGE_POS`,
`CONJ1` and `EXIT_CARRY_S`; the emitted branch does not apply that library, so it
remains open.

**(2) The inner `P*` bundle** (the partial-range rule's five-part antecedent):

```
`0 < MIN (i + 1) m - ((i + 1) - n) /\
 ensures arm (\s. <inner-at-N at pc+0x50>) … /\
 (!i'. … ==> ensures arm … <prologue>) /\
 (!i'. … ==> ensures arm … <body i'+1>) /\
 (!i'. … ==> ensures arm … <back edge>) /\
 ensures arm … <inner exit>`
```

This is the same pre-existing gap XCII.148–XCII.157 record.

**Because the artifact leaves 2 subgoals it does not close, so the evaluator
(`combine-answer-and-setup.py` / `run-answers.sh` / judge) is not run.** No `OK`, no
`PROFILE`; both `madd` rows stay `superseded`.

---

## 5. Six anchors byte-identical

Re-emitted by the live identity check
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY` = the six ids, which asserts
equality against `research/receipts/xcii22-provenance-audit.json`):

```
$ TEKMERION_XCII30_LIVE=1 … cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities
test live_answers_match_the_audit_identities ... ok

$ sha256sum /tmp/anchors159/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published identities exactly.

---

## 6. Tests, clippy, ledger

```
$ tools/cap.sh --timeout 3000 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=3294071 rc=0 sampled_group_peak_rss_kb=264944 max_process_vmhwm_kb=235588
$ grep -c 'test result: ok' <log>      # 104 suites, no FAILED/error line
104

$ tools/cap.sh --timeout 1800 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo clippy \
    --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.35s
cap.sh: group=3297440 rc=0 sampled_group_peak_rss_kb=2276844 max_process_vmhwm_kb=717036

$ tools/cap.sh --timeout 600 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo test \
    --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`accepted_count_matches_the_verdict_csvs` asserts exactly 253 official-accepted rows;
the ledger and aggregates are untouched.

The test `the_emit_path_uses_the_shared_close` (one renderer, no `BIGNUM_MADD`, no
`fn madd_*`) and `the_emitted_accumulate_set_equals_the_decoded_set` were updated to
the new behaviour: the second now asserts `build_arm` returns the generated candidate
(outer rule over `pc + 0x10`/`pc + 0x84`, `ENSURES_WHILE_PADOWN_TAC` with
`read X10 s = word p`, the addend bound, no `[1..9]`) instead of `expect_err`.

---

## 7. Diff

```
$ git diff --stat
 src/tools/emit.rs     | 142 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tests/tools_derive.rs |  31 +++++++++++-----
 2 files changed, 164 insertions(+), 9 deletions(-)
```

`emit.rs` adds one `assemble_madd_candidate` helper and two small hooks in the `madd`
arm (the answer slot, the assembly call, and the return); no routine is reformatted.

---

## 8. What this does **not** prove

- **The `madd` close still does not complete.** The emitted artifact leaves 2
  subgoals; no evaluator, no judge `OK`; both rows stay `superseded`, ledger 253.
- **The exit arithmetic and the inner `P*` bundle are open.** The emitted exit branch
  stops after the decoded simulation; the `dA`/`dB` + `BRIDGE_POS`/`CARRY_TERM`
  terminal bridge is rendered and cited by the obligation block but not stitched into
  the runnable branch, because the proven sequence needs the XCII.153/156/157 lemma
  library that the answer does not inline. That is the next wiring step (T11.29.6).
- **The count is the emitted artifact's, not a template's.** 2 is the number of
  subgoals `capture_emitted.sh` measured for `sha256=97880bcf…`; the old
  handwritten-candidate counts remain withdrawn as measurements of the artifact.
- **x86 `madd`** (T11.26.2) is untouched.

---

## 9. Reproduce

```
$ free -g
$ tools/cap.sh --timeout 1200 12G -- cargo build --offline --bin emit
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii159/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii159/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
    # rc=0; sha256=97880bcf…
$ cd ../..
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii159/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --lemmas .bench/xcii151/algebra-lemmas.ml --cap 12G --timeout 1200 \
    --workdir .bench/xcii159/capture_answer
    # rc=0, EMITTED_SUBGOALS=2
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=/tmp/anchors159.txt \
    tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```
