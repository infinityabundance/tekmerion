# XCII.181 — the last two `madd` exit obligations are discharged (T11.39.6(b))

**Status: all four T11.39.7 obligations are kernel-accepted.** XCII.180 wired the discovered
invariant `I = Z + W*C − S` (`W = 2 EXP (64 * val X9)`, `C = val X6 + B*val X7`) into the
emitted `madd` exit and emitted the four T11.39.7 obligations as real `SUBGOAL_THEN`s. The
kernel accepted two of them (init, back edge) and left two open: **exactness**
`val X6 + B*val X7 < B^2` and the **exit conservation** `Z + B^p*C = c + S`. This run
discharges both. The artifact moves from `497a24ca…` (398626 B) to **`7777d136…` (398833 B)**;
the capture's residual moves from **7 subgoals at `ce619266…` to 5 subgoals at
`c2865cfa…`** — the exit branch now contributes **no** residual, and the 5 remaining goals are
the pre-existing inner-loop residuals. T11.39.6(a), (b) and (c) all hold. The capture is not
closed (5 ≠ 0), so the evaluator is **not** run, both `madd` rows stay `superseded`, the ledger
is untouched at 253, and the six anchors are byte-identical.

Branch `staging`, one commit. Files: `src/tools/emit.rs` (the two obligation attempts in
`render_discovered_invariant_exit`, plus its doc comment), `tests/xcii181_exit_transport.rs`
(new, 3 tests), this receipt, `TODO.md`, `CHANGELOG.md`. No branch is created. `ledger/`,
aggregates, `REPORT.md`, `.bench/**`, evaluator/setup/objects, `xcii58-madd-shifts.md`, README
and tags are untouched. No `.o` is committed. No target template and no `CHEAT_TAC`: the exit
text is generated from `discover_madd_correction` on the real decoded chain. No library lemma
was minted, so `research/axis-a/kernel-lemmas.json` is unchanged.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **106 GB**; `cap = min(32G, available/3)` sized to the
task: 12G for build/test/clippy, 3G for each capture and each HOL probe):

```
              total        used        free      shared  buff/cache   available
Mem:             125          18          94           0          12         106
Swap:            125          17         108
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.07 avg300=0.37 total=1032670519
full avg10=0.00 avg60=0.07 avg300=0.34 total=1024928697
```

`free -g` after the last run (available **106 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          18          98           0           9         106
Swap:            125          17         107
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.54 avg60=1.54 avg300=0.57 total=1035008833
full avg10=0.54 avg60=1.49 avg300=0.53 total=1027106084
```

Every build, test, clippy, capture and probe ran through `tools/cap.sh`, one process at a time
(`--test-threads=1`, one capture at a time). No cap fired. The 30-odd HOL probes used to pin the
tactic text were each `tools/cap.sh 3G`; the largest of them peaked at
`sampled_group_peak_rss_kb=159748` (group `578600`), so none was anywhere near its cap. Cap
lines for the final tree, verbatim and in order:

```
cap.sh: group=611606 rc=0  sampled_group_peak_rss_kb=4015256 max_process_vmhwm_kb=1364508  # cargo build --offline --bins (12G)
cap.sh: group=614672 rc=0  sampled_group_peak_rss_kb=4047952 max_process_vmhwm_kb=2923744  # xcii181 tests (12G)
cap.sh: group=617147 rc=20 sampled_group_peak_rss_kb=39196   max_process_vmhwm_kb=11000    # final madd capture (3G); rc=20 is Residual, not a cap
cap.sh: group=619560 rc=0  sampled_group_peak_rss_kb=414456  max_process_vmhwm_kb=416256   # six anchors (12G)
cap.sh: group=619743 rc=0  sampled_group_peak_rss_kb=1568200 max_process_vmhwm_kb=775432   # clippy -D warnings (12G)
cap.sh: group=620726 rc=0  sampled_group_peak_rss_kb=3403312 max_process_vmhwm_kb=1755168  # full suite (12G)
```

## 2. Why the exactness obligation stayed open (the root cause, measured)

The XCII.180 attempt derived the two word bounds with `VAL_BOUND` and then ended in
`ARITH_TAC`:

```
SUBGOAL_THEN `val (read X6 s3) < 2 EXP 64` ASSUME_TAC THENL [ … VAL_BOUND … ] THEN
SUBGOAL_THEN `val (read X7 s3) < 2 EXP 64` ASSUME_TAC THENL [ … VAL_BOUND … ] THEN
ARITH_TAC
```

and it failed. The reason is not the bounds: in this kernel `ARITH_TAC` is

```
.bench/hol-light-stamp3/int.ml:2183: let ARITH_TAC = CONV_TAC(EQT_INTRO o ARITH_RULE);;
```

a **conversion**. It rewrites the conclusion and never reads the goal's hypotheses, so the two
bounds it had just assumed were invisible. A probe against the sealed prelude shows the split
exactly:

```
# the same implication as a term is proved ...
prove(`!a:num b:num. a < 2 EXP 64 /\ b < 2 EXP 64 ==> a + 2 EXP 64 * b < 2 EXP 128`, ARITH_TAC)
  -> ok
# ... but the same inequality with the bounds as assumptions is not:
ARITH_RULE `val (read X6 s) + 2 EXP 64 * val (read X7 s) < 2 EXP 128`:
  REAL_ARITH `~(&0 <= real_of_int _301831 /\ &0 <= real_of_int _301832 /\
     &340282366920938463463374607431768211456 <=
     real_of_int _301831 + &18446744073709551616 * real_of_int _301832)`:
  linear_ineqs: no contradiction
```

The printed linear problem contains only `&0 <= …` (num non-negativity) — the two upper bounds
are absent. This is the same residual XCII.180 recorded as "open", with its cause now named.

## 3. The two discharges

### 3.1 Exactness — derived from the word bounds

The emitted attempt now proves the general arithmetic fact once (where `ARITH_TAC` *does* see
the bounds, because they are part of the converted term), derives each register bound from
`VAL_BOUND` at `int64`, and instantiates. Verbatim from the artifact (line 8135 of
`emitted.tactic`):

```
TRY (SUBGOAL_THEN `!a:num b:num. a < 2 EXP 64 /\ b < 2 EXP 64 ==> a + 2 EXP 64 * b < 2 EXP 128`
       ASSUME_TAC THENL
     [ ARITH_TAC ;
       SUBGOAL_THEN `val (read X6 s3) < 2 EXP 64` ASSUME_TAC THENL
       [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s3):int64` VAL_BOUND)); ALL_TAC ] THEN
       SUBGOAL_THEN `val (read X7 s3) < 2 EXP 64` ASSUME_TAC THENL
       [ MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X7 s3):int64` VAL_BOUND)); ALL_TAC ] THEN
       FIRST_X_ASSUM MATCH_MP_TAC THEN ASM_REWRITE_TAC[] ])
  THEN ALL_TAC
```

The obligation itself is unchanged — `SUBGOAL_THEN `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128``
— so the statement was not weakened. Nothing is assumed: both bounds are discharged by
`VAL_BOUND` applied to an `int64`, and the general fact is closed in the same proof. A probe
against the sealed prelude with the full messy context (the `!v. 2 EXP …` hypothesis, the
flag `ival` hypothesis, the `c < 2 EXP (64*p)` hypothesis) closes with this exact text.

The stronger `C + z_old + P < B^3` phrasing in T11.39.7 is implied by `C < B^2` with
`z_old < B` and `P < B`; the emitter does not emit it separately, and the state it needs
(`C < B^2`) is the one proved.

### 3.2 Exit conservation — transported by the exit simulation

The exit branch runs

```
GHOST_INTRO_TAC `cout:int64` `read X6` THEN ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN …
```

i.e. it captures the returned word and simulates the three exit instructions from the loop-end
state. The three exit instructions write no destination memory, so the simulation carries the
loop-end equality to the post-exit state `s3` as a hypothesis. The obligation is stated in the
discovered invariant's spelling:

```
SUBGOAL_THEN `2 EXP (64 * val (read X9 s3)) *
               (2 EXP 64*val (read X7 s3) + val (read X6 s3)) +
               bignum_from_memory(word z,p) s3 =
               c + nsum {x9 | x9 < val (read X9 s3)} ( … )`
  ASSUME_TAC THENL
  [ (TRY (REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]) THEN ALL_TAC) ;
    <XCII.178/XCII.180 stitch> ]
```

and is closed by rewriting the destination read into the `bignum_from_memory` spelling the
transported hypothesis uses, then rewriting with it.

The evidence that this is a transport and not a free assumption is in the XCII.180 capture's
residual (identical statement, identical context; only the attempt text changed). After the old
`ASM_REWRITE_TAC[]` the conservation goal was

```
2 EXP (64 * p) * (2 EXP 64 * val (read X7 s3) + val cout) +
bignum_from_memory (word z,p) s3 =
c + nsum {x9 | x9 < p} ( … )
```

and the context contained, at `s3`,

```
[17] 2 EXP (64 * p) * (2 EXP 64 * val (read X7 s3) + val cout) +
     read (memory :> bytes (word z,8 * p)) s3 =
     c + nsum {x9 | x9 < p} ( … )
[16] read X6 s3 = cout
[20] read X9 s3 = word p
```

— the loop-end equality with the destination read written through the (unmodified) memory, at
the post-exit state. XCII.180's hypothesis 17 is exactly the transported invariant; the new
attempt closes the obligation against it. A standalone probe proves the same rewrite shape
(`(W*C + read (bytes(z,8p)) s = c + S) ==> (W*C + bignum_from_memory(z,p) s = c + S)`).

## 4. The emitted artifact and the per-goal result

The final emitted answer (`--mode answer`) is `7777d136…`, 398833 bytes:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii181/final2
emitted tactic: …/emitted.tactic bytes=398833 sha256=7777d136c0eb4add778b6928211f18fc5476042607b8ec2749c7cedf6ab5af8d
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=4cda823d0c9473a0d7bb9d2cc133a2bf1b21635bead050ec87169fdb6aaf8508
CAPTURE_OUTCOME={"outcome":"Residual",…,"subgoals":5,"snapshot_sha256":"c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042","snapshot_bytes":25975,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=617147 rc=20 sampled_group_peak_rss_kb=39196 max_process_vmhwm_kb=11000
```

The five residual goals, by their printed terms — the same set and the same snapshot as the
pre-obligation XCII.178 capture, i.e. the exit branch adds nothing:

| # | goal (abbreviated) | origin |
|---|---|---|
| 1 | `exists A C Zi. A = C + Zi + nsum {k1 | …}` | inner-exit conservation (XCII.178 residual) |
| 2 | `exists s. val (read X6 s1) < 2 EXP 64 /\ … read (memory :> bytes64 (z+8j)) s5 = …` | inner pointwise frame (XCII.178 residual) |
| 3 | `val (read X6 s8) + 18446744073709551616 * val (read X7 s8) + 340282366920938463463374607431768211456 * val (read X8 s8) = …` | inner body accumulator (XCII.178 residual) |
| 4 | `ensures arm (…)` (inner `P*` zero-trip / initial) | XCII.178 residual |
| 5 | `ensures arm (…)` (outer body / nested inner loop) | XCII.178 residual |

Per-obligation result of the exit certificate:

| obligation | statement | result |
|---|---|---|
| init | `2 EXP (64 * 0) = 1` | kernel-accepted (was already) |
| back edge | `!v. 2 EXP (64*(v+1)) = 2 EXP 64 * 2 EXP (64*v)` | kernel-accepted (was already) |
| exactness | `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128` | **kernel-accepted (this run)** |
| exit | `W*C + Z = c + S` at `s3` | **kernel-accepted (this run)** |

Because both newly-proved obligations are hypotheses of the exit's main branch, and the main
exit goal closed in XCII.180 already under them, the outer exit branch is now closed
unconditionally. The capture is `Residual` (rc=20), not `TacticFailed` (rc=21).

## 5. The three T11.39.6 acceptance criteria

| criterion | status |
|---|---|
| (a) the `madd` outer back edge returns `Candidate` with the **discovery** branch | **holds** — unchanged from XCII.179/180: `discover_madd_correction` returns `Candidate { branch: ResidualMonomial }` and the emitter consumes it |
| (b) the stamped kernel accepts `D_T I = W*(pass)` | **holds** — all four T11.39.7 kernel obligations are accepted in the sealed capture; the exit branch adds no residual, so the certificate is no longer an open assumption |
| (c) the residual snapshot changes from `e79ec552…` | **holds** — the snapshot is `c2865cfa…` (5 subgoals, 25975 B), and the artifact is `497a24ca…` → `7777d136…` |

The capture does not reach 0 subgoals, so the evaluator (`run-answers.sh`) is **not** run; both
`madd` rows stay `superseded`. Nothing here claims the `madd` theorem is proved.

## 6. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii181/anchors-final`):

```
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 2.30s
cap.sh: group=619560 rc=0 sampled_group_peak_rss_kb=414456 max_process_vmhwm_kb=416256
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 7. Tests, clippy, full suite, ledger

The three new tests (`tests/xcii181_exit_transport.rs`):

```
running 3 tests
test all_four_obligations_are_still_real_subgoals ... ok
test the_exactness_obligation_derives_the_bound_from_the_word_bounds ... ok
test the_exit_conservation_is_discharged_from_the_transported_invariant ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.02s
cap.sh: group=614672 rc=0 sampled_group_peak_rss_kb=4047952 max_process_vmhwm_kb=2923744
```

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; 114 `test result: ok` blocks; 0 `FAILED`/`panicked at`/`^error` lines
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.41s
cap.sh: group=620726 rc=0 sampled_group_peak_rss_kb=3403312 max_process_vmhwm_kb=1755168
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.84s
cap.sh: group=619743 rc=0 sampled_group_peak_rss_kb=1568200 max_process_vmhwm_kb=775432
```

`research/axis-a/evidence-keys.csv` has **253** data rows (`tail -n +2 … | wc -l` → `253`)
and is not modified; no ledger or aggregate file is touched.

## 8. What remains uncertified

* **The `madd` proof is not closed.** The capture is `Residual` at 5 subgoals (the inner-loop
  residuals of T11.31.6/T11.34.1: the inner-exit `exists A C Zi` carrier bundle, the `exists s`
  pre-store frame, the inner body accumulator identity, and the two inner `ensures` goals). The
  evaluator is not run and both rows stay `superseded`.
* **The exactness statement is `C < B^2`, not the `C + z_old + P < B^3` phrasing** of T11.39.7.
  The two are related (`C < B^2`, `z_old < B`, `P < B` imply `< B^3`), and `C < B^2` is the
  premise the update step needs, but the triple-sum form is not separately emitted.
* **T11.34.1 (pre-store decomposition) is unchanged.** This run closes the *outer exit
  certificate*; the inner pre-store frame is still residual 2.
* Still open: T11.39.4 (Bareiss provenance and the separating functional certificate), T11.39.8
  (one ghost per memory-index expression), T11.39.9 (validation order), T11.39.10
  (contamination note), T11.26.1 (the chain is not kernel-certified end to end).

## 9. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1200 12G -- cargo build --offline --bins
tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii181_exit_transport -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii181/final2   # EMITTED_SUBGOALS=5, snapshot c2865cfa
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii181/anchors-final \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii181/anchors-final/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
```

The capture artefacts and anchor dumps live under `.bench/xcii181/**` and are git-ignored.
