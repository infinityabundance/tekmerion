# XCII.199 — inner `NESTED_CONSERVATION` witness experiment (negative)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `7f6ae02` (as checked out)
- Deliverable: test the two candidate instantiations of the three existential
  witnesses in the `madd` inner-exit residual (goal 0), one sealed capture each,
  and wire a witness into `inner_padown_close` only if one closes **and** is
  derivable from the decoded plan.
- Result: **neither instantiation closed**. `src/tools/emit.rs` is left
  unchanged; `tests/xcii199_inner_witness.rs` pins the uninstantiated step.

## Resource guards (recorded before the captures)

`free -g` and `cat /proc/pressure/memory` before the first capture:

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          97           0          10         106
Swap:            125          28          96
some avg10=0.27 avg60=0.20 avg300=0.39 total=1072105049
full avg10=0.27 avg60=0.20 avg300=0.37 total=1062768174
```

Before the second capture (after attempt 1):

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          97           0          10         106
Swap:            125          28          96
some avg10=0.00 avg60=0.02 avg300=0.26 total=1072111440
full avg10=0.00 avg60=0.02 avg300=0.25 total=1062774141
```

Every capture ran through `tools/cap.sh` at 3 G, one at a time, with no other
build running. There is no `cap.sh` report from the emitter-only dry runs; the
two capture wrappers reported the lines quoted below.

The command (identical for both attempts except for the emitter text between
them):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii199/final
```

## The goal under test

Baseline capture (`XCII.185`, `.bench/xcii185/final/goals.list`, 400537 B
artifact, snapshot `c2865cfa…`). Goal 0 is the three-premise obligation left by
`MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION)`; `A`, `C`, `Zi`
are the only unresolved metavariables:

```
GOAL index=0 hypotheses=120 conclusion=exists A C Zi. A = C + Zi + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5)) /\ A = 2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1) /\ 2 EXP 64 EXP i * C + 2 EXP 64 EXP i * Zi + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
```

The hypotheses the witnesses would have to meet (verbatim from the same dump;
indices unchanged in both attempt dumps):

```
HYP goal=0 index=35 term=val (read X6 s0) + 2 EXP 64 * val (read X7 s0) + 2 EXP (2 * 64) * val (read X8 s0) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - 0} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s0) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s0))
HYP goal=0 index=43 term=val (read X6 s1) + 2 EXP 64 * val (read X7 s1) + 2 EXP (2 * 64) * val (read X8 s1) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - 0} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s1))
HYP goal=0 index=44 term=2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + read (memory :> bytes (word z,8 * p)) s1 = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k)))))) s1)))
HYP goal=0 index=56 term=nsum ({j | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1)) = Rghost
HYP goal=0 index=84 term=read X6 s3 = read X7 s2
HYP goal=0 index=86 term=read X6 s4 = read X7 s2
HYP goal=0 index=100 term=read X7 s4 = read X8 s3
HYP goal=0 index=103 term=read X7 s5 = read X8 s3
HYP goal=0 index=116 term=read X6 s5 = read X7 s2
```

`HYP index=43` is at `s1` and `HYP index=44` is at `s1`; the goal's `D` and `S`
are at `s5`, and `A`'s second conjunct is at `s3`/`s2`/`s1`. There is no
hypothesis equating `read X7 s2` with `read X7 s1`, `read X8 s3` with
`read X8 s1`, the `s0`/`s1` sums with the `s5` sums, or the store decomposition
of goal 2 (the sibling `exists s. …` goal, not a hypothesis of goal 0).

## Attempt 1 — `C = 2 EXP 64 * h0 + l0`

Temporary emitter text spliced after the existing
`REWRITE_TAC[EXP_MULT; SUB_0; GSYM ADD_ASSOC]`:

```ocaml
TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION) THEN
     MAP_EVERY EXISTS_TAC
       [`2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1)`;
        `2 EXP 64 * h0 + l0`;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)`] THEN
     ASM_REWRITE_TAC[ADD_ASSOC] THEN ARITH_TAC)
```

Capture output (verbatim):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii199/final/emitted.tactic bytes=400787 sha256=a3baa481a4ff604fd6f774b5d7b00b838c925339992a83947fd1c6e524cfd10d
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"7421617fe1b25d46d649c046f69e84cb798cdadef89a6a8f504f5e97cdfe9ab3","subgoals":5,"snapshot_sha256":"f2fa5318aa2b517f7bb911af1e4190aa50aa19891ed93072fb9a50b43f0d2705","snapshot_bytes":25786,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=1321700 rc=20 sampled_group_peak_rss_kb=143144 max_process_vmhwm_kb=138312
```

The subgoal count is unchanged at 5, but goal 0 is no longer the existential
package: the outer `TRY` reverted the carriers block to the equation as it stood
*before* `MATCH_MP_TAC`. The transcript therefore cannot say which of the three
premises failed — only that the composite did not close. That reverted goal 0
is:

```
GOAL index=0 hypotheses=120 conclusion=2 EXP 64 EXP SUC i * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + 2 EXP 64 EXP i * val (read X6 s1) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5))) + 2 EXP 64 EXP i * nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
```

That is exactly `NESTED_CONSERVATION`'s conclusion with the chosen `C'`, `znew`,
`rest`, `S`, `D`, so the failure is in the premise package, not in the matching.
The attempt artifacts are preserved under `.bench/xcii199/attempt1/`
(400787-byte tactic, same SHA-256 as above; console and `goals1.list` beside it).

## Attempt 2 — `C = 2 EXP 64 * val (read X7 s0) + val (read X6 s0)`

Because attempt 1's outer `TRY` hid which premise failed, attempt 2 splits the
three premises into separate observable subgoals (`REPEAT CONJ_TAC`) and puts
`TRY` only around the arithmetic, so a non-closing premise stays in the
transcript instead of reverting:

```ocaml
TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION) THEN
     MAP_EVERY EXISTS_TAC
       [`2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1)`;
        `2 EXP 64 * val (read X7 s0) + val (read X6 s0)`;
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)`] THEN
     REPEAT CONJ_TAC THENL
       [ ASM_REWRITE_TAC[ADD_ASSOC];
         ASM_REWRITE_TAC[ADD_ASSOC];
         ASM_REWRITE_TAC[ADD_ASSOC] ])
```

Capture output (verbatim):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii199/final/emitted.tactic bytes=400882 sha256=c0c21f23275a99fcc1be57150d678d0661d8afe0190da32dd3b487e074a3012f
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"b7c64f376982b1613536cc1010c3010d5ced19c48497c5e09f739fab151691fc","subgoals":6,"snapshot_sha256":"213fd2942938cdaafd75497fa6849666ae5d79562ad03d2170a4064fe023db3c","snapshot_bytes":33390,"verified_close":false}
EMITTED_SUBGOALS=6
cap.sh: group=1326844 rc=20 sampled_group_peak_rss_kb=145144 max_process_vmhwm_kb=140332
```

`A` and the second premise closed; the first and third premises remain. The
two residual goals (verbatim, `capture_outcome list-goals` on
`.bench/xcii199/final/emitted.console`, saved as `.bench/xcii199/goals2.list`):

```
GOAL index=0 hypotheses=120 conclusion=(2 EXP 64 EXP i * (2 EXP 64 * val (read X7 s0) + val (read X6 s0)) + 2 EXP 64 EXP i * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
GOAL index=1 hypotheses=120 conclusion=2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1) = ((2 EXP 64 * val (read X7 s0) + val (read X6 s0)) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
```

The remaining four goals are unchanged from `XCII.185` (goal 2 is the sibling
store decomposition; goals 3–5 are the loop obligations the capture also
leaves).

## Why neither witness can close here

Write the second premise (closed by both attempts) as

```
A = B*C' + znew,   B = 2 EXP 64, C' = B*val(read X8 s3) + val(read X7 s2),
znew = val(read X6 s1).
```

Then the first and third premises are, after substituting `A`,

```
P1: B*C' + znew = C + Zi + D5
P3: B^i*C + B^i*Zi + Rghost = c + S5
```

Adding `B^i*P1` to `P3` cancels `B^i*C` and `B^i*Zi`, so `P1 /\ P3` is
*equivalent* to the `NESTED_CONSERVATION` conclusion. Consequently no choice of
`(C, Zi)` alone can make both premises provable unless that conclusion is
provable from the residual hypotheses. Attempt 2's two residuals show the
mismatch directly:

- `P1` has `s3`/`s2`/`s5` on the left and `s0`/`s1` on the right.
- `P3` has `s5`-indexed `S` and `s0`/`s1`-indexed registers, while `HYP
  index=44` is `s1`-indexed and `HYP index=56` is the `s1`-indexed complement.

The hypotheses that could bridge them (`read X7 s2 = read X7 s1`,
`read X8 s3 = read X8 s1`, `S5 = S1`, `D5 = D1`, and goal 2's decomposition)
are absent from the 120 hypotheses. The kernel lemma is sound; the residual is
the expected split, not a proof of the postcondition.

## Derivability from the decoded plan

`render_derived_exit_tactic` receives `result`, `body_index`, `len_p`,
`pre_state`, `post_state` and the low register, and reads the rest from
`kernel`, `roles`, `body`, `steps`, `outer`, `summation`.

- `Zi` **is** derivable: `val (read (memory :> bytes64 (word_add (word {result})
  (word (8 * {body_index})))) {pre_state})`, with `pre_state = s1`.
- `A` is **not** derivable: its second conjunct is fixed by the goal's
  post-store shape (`read X8 s3`, `read X7 s2`), i.e. the register reads at the
  individual exit instructions. `s2` and `s3` are per-instruction step counts in
  the `ENSURES` simulation, not transition endpoints in the plan; `roles` exposes
  the carry registers (`X6`, `X7`, `X8`) but not which simulation step reads
  which one. The emitter has no term for `s2`/`s3`.
- `C = 2 EXP 64 * h0 + l0` names the outer invariant's carry `h0`/`l0`, which are
  not part of the decoded plan either; the alternative `C = B*val(read X7 s0) +
  val(read X6 s0)` needs `s0`, a state before the exit simulation, also not
  passed to the renderer.

Per the task instruction ("if the state at which `X7`/`X8` are read cannot be
derived (it is a per-instruction step count), say so and leave the tactic
unchanged"), the emitter is left unchanged.

## Tree state

`src/tools/emit.rs` was edited only for the two captures and reverted with
`git checkout -- src/tools/emit.rs`; `git status --short` is clean for it. The
new test `tests/xcii199_inner_witness.rs` renders the tactic from the real
decoded `madd` chain and asserts:

- the rendered step still ends in
  `TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION))`;
- it contains no `EXISTS_TAC` and no `X7`/`X8`/`h0`/`l0` witness;
- `emit.rs` contains the uninstantiated step and none of the XCII.199
  experimental witness text.

`cargo test --offline --test xcii199_inner_witness` passes (2 tests).

## Validation

Full suite, run through the memory wrapper (one command at a time):

```
tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=1344390 rc=0 sampled_group_peak_rss_kb=6051584 max_process_vmhwm_kb=751668
```

`cargo clippy --offline --all-targets -- -D warnings` exits 0:

```
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.22s
clippy_rc=0
```

`git status --short` at the end shows only the two new deliverable files:

```
?? research/receipts/xcii199-inner-witness.md
?? tests/xcii199_inner_witness.rs
```
