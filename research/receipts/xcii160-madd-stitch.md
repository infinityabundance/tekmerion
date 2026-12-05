# XCII.160 — the `madd` library is in the answer and the exit closes (T11.29.6 / T11.26.1)

**Status: the emitted `madd` answer now carries its own proved lemma library and
stitches the outer exit. Captured from the emitter's own artifact the residual drops
from 2 to 1: both exit conjuncts close — the `lowdigits` conjunct and the returned
carry. The single remaining subgoal is the inner `P*` antecedent
(`ENSURES_WHILE_PADOWN_TAC`), which is emitted and reported, not closed. The close
therefore does not reach 0, so the evaluator is not run and no judge `OK` is claimed;
both `madd` rows stay `superseded` and the ledger is untouched at 253. Six anchors are
byte-identical, `cargo test --offline` is green (104 suites), and clippy
`-D warnings` is clean.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                     # before the capture / final test runs
               total        used        free      shared  buff/cache   available
Mem:             125          82          39           0           4          43
Swap:            125         125           0

$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  149G  89% /mnt/1tb_kingston
```

Cap = `min(12G, available/3)` = **12G** (43G available); the single-task emission and
each anchor used 4G; the HOL captures used 6G and peaked at ~187 MB. Every command ran
through `tools/cap.sh`, one proof at a time, no network, and the stamped kernel
`.bench/hol-light-stamp3` plus the approved genuine prelude `.bench/xcii34/gen` were
reused with no rebuild. `.bench/` is git-ignored.

---

## 2. The in-answer lemma library (required item 1)

New `src/tools/arith_derive/madd_library.rs` embeds the exit/bridge algebra as one
`pub const MADD_LIBRARY: &str`. `emit --mode answer` inlines it only for a tactic that
carries `TEKMERION_MADD_STITCH` (the `madd` exit branch), so add/sub answers are
byte-identical. Every lemma is an in-answer `prove` from the benchmark prelude; no
`CHEAT_TAC`, no `mk_thm`, and no `.bench` artifact is read or named.

Measured in the sealed environment (`.bench/xcii160/lemprobe/run.log`; kernel +
genuine prelude, each lemma proved then queried with `hyp` and `stamp_of`):

```
$ .bench/xcii160/lemprobe/probe.exe
===LEMMA LEVELF hyps=0 mask=1,2,3===
===LEMMA LEVEL2G hyps=0 mask=1,2,3===
===LEMMA REINDEX hyps=0 mask=1,2,3===
===LEMMA PROD2 hyps=0 mask=1,2,3===
===LEMMA BIGPROD hyps=0 mask=1,2,3===
===LEMMA TRUNCEQ hyps=0 mask=1,2,3===
===LEMMA CARRY hyps=0 mask=1,2,3===
===LEMMA TRUNCCONG hyps=0 mask=1,2,3===
===LEMMA DIAG_TRUNC hyps=0 mask=1,2,3===
===LEMMA CONV_TRUNC hyps=0 mask=1,2,3===
===LEMMA CONV_TRUNC_ADD hyps=0 mask=1,2,3===
===LEMMA CARRY_TERM hyps=0 mask=1,2,3===
===LEMMA BRIDGE_POS hyps=0 mask=1,2,3===
===LEMMA CONJ1 hyps=0 mask=1,2,3===
===LEMMA CARRY_LAST hyps=0 mask=1,2,3===
===LEMMA EXIT_CARRY hyps=0 mask=1,2,3===
===LEMMA SUM_RECOVER hyps=0 mask=1,2,3===
===LEMMA EXP2_LE hyps=0 mask=1,2,3===
===LEMMA PROD_BOUND hyps=0 mask=1,2,3===
===LEMMA EXIT_CARRY_S hyps=0 mask=1,2,3===
===LEMMA ACC_BOUND_3WORD hyps=0 mask=1,2,3===
===LEMMAS DONE===
```

All 21 are `hyps=0` and carry only the three foundational axioms (`mask 1,2,3`). The
statements are unchanged from XCII.151/153/156/157; none was weakened.

---

## 3. The stitched exit (required item 2)

`src/tools/emit.rs::terminal_exit_stitch` builds one OCaml tactic expression from the
parsed statement's variables and the exit state. The emitted exit branch is

```
(* TEKMERION_MADD_STITCH *)
GHOST_INTRO_TAC `cout:int64` `read X6` THEN ARM_SIM_TAC <EXEC> (1--3) THEN
(let dA_def : term = `dA = \u. val(read(memory :> bytes64(word_add (word x) (word(8*u))))) s3` in
 let dB_def : term = ... in
 let s_named = ... dA/dB ... in
 let t_rhs   = nsum {i,j | i<m /\ j<n /\ i+j<p} (\(i,j). B^(i+j)*(dA i * dB j)) in
 let d_rhs   = nsum {k | k<p} (\k. B^k * nsum {i,j | ... i+j=k} ...) in
 let s_inline = <the invariant's raw-memory read sum> in
 ...
 ABBREV_TAC dA_def THEN ABBREV_TAC dB_def THEN
 SUBGOAL_THEN (s_inline = s_named) ...   THENL [GSYM (ASSUME eqA); GSYM (ASSUME eqB); BETA_THM; ...] THEN
 SUBGOAL_THEN (s_named = t_rhs) ...      THENL [REWRITE_TAC[REINDEX]; ...] THEN
 SUBGOAL_THEN (t_rhs = d_rhs) ...        THENL [REWRITE_TAC[GSYM DIAG_TRUNC]; ...] THEN
 <mem < B^p by BIGNUM_FROM_MEMORY_BOUND> THEN
 <nsum dA = a, nsum dB = b by SUM_RECOVER> THEN
 <(d_rhs + c) MOD B^p = lowdigits(a*b+c) p by BRIDGE_POS> THEN
 CONJ_TAC THENL [ <conjunct 1 by CONJ1> ; DISCH_TAC THEN
   <a < B^m, b < B^n by BIGNUM_FROM_MEMORY_BOUND> THEN
   <a*b < B^p by PROD_BOUND> THEN
   <d_rhs = a*b by DIAG_TRUNC/TRUNCEQ/BIGPROD> THEN
   <mem = (a*b+c) MOD B^p by CONJ1> THEN
   <0 < p> THEN
   MATCH_MP_TAC EXIT_CARRY_S THEN ASM_REWRITE_TAC[] ])
```

The full parameterised text is `terminal_exit_stitch` in `src/tools/emit.rs`; the
emitted copy is in `.bench/xcii160/capture_final/emitted.tactic`. `dA`/`dB` are the
exit state's operand reads, `x`/`y`/`z` come from the role map, and `a,b,c,m,n,p` from
the typed plan.

---

## 4. The emitted artifact and the real residual

```
$ ../../target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .../answer.txt
ROUTE_REASON reason=madd-answer bytes=9331 count=p outer_head=pc + 0x10
             outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=9331 ...
$ sha256sum .../answer.txt
3355dda8d340e0d878531fd31c3b73260e8c21dc625e7b2193c561a3e6400d7a  376546 bytes
```

Two separate emissions produced the same bytes and SHA. The bare generated tactic is
9331 bytes; the inlined answer is 376546 bytes (the difference is the lemma library).

The capture against the stamped kernel + genuine prelude, using the emitted artifact
and **no external lemma file**:

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii160/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 6G --timeout 2400 --workdir .bench/xcii160/capture_final
emitted tactic: .../emitted.tactic bytes=376546 sha256=3355dda8...
=== capture exit rc=0 ===
===RESIDUAL===
1 subgoal (1 total)
EMITTED_SUBGOALS=1
```

`tools/capture_emitted.sh` previously matched only the plural `subgoals`; it now
matches `subgoals?`, so a one-goal residual is reported as `1` rather than `unknown`.
This is a counting fix, not a proof change.

### 4.1 The one remaining goal (verbatim head; full text in `.bench`)

```
`0 < MIN (i + 1) m - ((i + 1) - n) /\
 ensures arm
 (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
      read PC s = word (pc + 16) /\
      read X0 s = word p /\ ... /\ read X9 s = word i /\
      ... inv i ... /\ val (read X6 s) = l0 /\ val (read X7 s) = h0)
 (\s. read PC s = word (pc + 80) /\
      val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2*64)*val (read X8 s) =
      2 EXP 64*h0 + l0 + val(read z[i]) s +
      nsum {j | j < MIN (i+1) m - ((i+1)-n) - (MIN (i+1) m - ((i+1)-n))} (...)
      /\ read X10 s = word (MIN (i+1) m - ((i+1)-n)))
 C /\
 (forall i'. ... ==> ensures arm ... <inner body>) /\
 (forall i'. ... ==> ensures arm ... <back edge>) /\
 ensures arm ... <full diagonal> ... <outer invariant at i+1> ...`
```

**The exit goal is gone**: the residual text contains no `lowdigits (a * b + c) p`
(`grep -c` returns 0). The stack is exactly the five-part `PADOWN` antecedent.

---

## 5. The inner `P*` bundle: attempts and the exact stop (required item 3)

The inner bundle was not stitched into the artifact. Two attempts were made in the
sealed kernel and are recorded honestly:

1. **Outer-body zero split + branch split at `pc+0x38`.** Split the inner initial
   ensures into `pc+16 → pc+0x38` (`ARM_ACCSIM_TAC [2;3] (1--10)`) and
   `pc+0x38 → pc+0x50`. The first simulation runs cleanly to `s10` and the `b.ls`
   condition resolves (the manual `FIND_ASM_THEN … read PC s10` / `VAL_INT64_TAC` /
   `VAL_WORD_SUB_EQ_0` sequence succeeds). The second simulation fails at the third
   stepped instruction with

   ```
   Failure("ARM_CONV: can't find `read PC .. = ..` from ths")
   ```

   so the mid-state predicate does not survive into the second `ensures` frame in the
   form `ARM_CONV` needs.

2. **Simulate the prologue on the post-state goal.** After `ARM_ACCSIM_TAC (1--10)`
   leaves the `ensures` frame, `ARM_STEPS_TAC` cannot continue: it builds `arm s s'`
   from `rand w` and fails with

   ```
   Failure("mk_comb: types do not agree")
   ```

   because the remaining goal is the post-state conjunction, not an `ensures`.

These are proof-plumbing failures in the inner simulation, not a counterexample. The
side condition `0 < MIN (i+1) m - ((i+1)-n)` additionally requires a zero-trip split
of the outer body (the extent can be 0 for `i+1 > min(m,n)`); the current artifact
applies `ENSURES_WHILE_PADOWN_TAC` directly, so the side condition is part of the
reported residual. Closing it needs the split plus the four inner ensures, which is
the next step.

**Consequence: `EMITTED_SUBGOALS=1`, not 0. The evaluator is not run.** No
`combine-answer-and-setup.py`, no `run-answers.sh`, no judge `OK`, no `PROFILE`; both
`madd` rows stay `superseded`.

---

## 6. Six anchors byte-identical

Re-emitted by the live identity check (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY` = the six ids), which asserts equality against
`research/receipts/xcii22-provenance-audit.json`:

```
$ sha256sum /tmp/anchors160/*.txt                                   bytes
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt            376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt            376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt            372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt            376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt    373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt    377206
```

All six match the published identities exactly.

---

## 7. Tests, clippy, ledger

```
$ tools/cap.sh --timeout 3000 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
test result: ok. 104 suites (no FAILED line)
cap.sh: group=3459741 rc=0 sampled_group_peak_rss_kb=2292836 max_process_vmhwm_kb=745296

$ tools/cap.sh --timeout 1800 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo clippy \
    --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.64s

$ tools/cap.sh --timeout 600 12G -- cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`axis_a_ledger` still asserts exactly **253** `official_accepted` rows; the ledger and
aggregates are untouched. `tests/tools_derive.rs` now also asserts the exit references
`BRIDGE_POS`/`CONJ1`/`PROD_BOUND`/`EXIT_CARRY_S`, that `inlined_answer` contains the
`prove` sites of the seven load-bearing lemmas (including `ACC_BOUND_3WORD`), and that
the embedded library names no `.bench` path.

---

## 8. Diff

```
$ git --no-pager diff --stat
 CHANGELOG.md                  |  24 +++++++++++++
 TODO.md                       |  30 +++++++++++++++-
 src/tools/arith_derive/mod.rs |   2 ++
 src/tools/emit.rs             | 122 +++++++++++++++++++++++++++++++++++++++++-
 tests/tools_derive.rs         |  30 ++++++++++++++++
 tools/capture_emitted.sh      |   2 +-
 6 files changed, 207 insertions(+), 3 deletions(-)
```

plus the new (untracked at diff time) `src/tools/arith_derive/madd_library.rs`.

---

## 9. What this does **not** prove

- **The `madd` close is not complete.** The emitted artifact leaves 1 subgoal; no
  evaluator run, no judge `OK`, no `PROFILE`; both rows remain `superseded`, ledger 253.
- **The inner `P*` bundle is reported, not closed** (§5). The side condition and the
  four inner ensures remain; the zero-trip split has not been added to the artifact.
- **The exit stitch is applied, not merely cited.** Both exit conjuncts close in the
  capture; this is the first time the emitted artifact reaches 1 residual.
- **Scope.** ARM `madd`, base `B = 2^64`. x86 `madd` (T11.26.2) and family reuse
  (T11.27.7) are untouched.

---

## 10. Reproduce

```
$ free -g
$ tools/cap.sh --timeout 1200 12G -- cargo build --offline --bin emit
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii160/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii160/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
$ cd ../..
$ sha256sum .bench/xcii160/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
    # 3355dda8…  376546 bytes
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii160/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 6G --timeout 2400 --workdir .bench/xcii160/capture_final
    # EMITTED_SUBGOALS=1
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=/tmp/anchors160.txt \
    TEKMERION_XCII30_DUMP=/tmp/anchors160 cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii160/**`) are git-ignored.
