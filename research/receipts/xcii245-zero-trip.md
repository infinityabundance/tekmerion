# XCII.245 — the goal-1 zero-trip conservation closes (T11.46.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable: land the goal-1 assembly (ghost `I(i)` across the store, accumulator
  close at `s11`, `CONSERV_ZERO`), add a strict flag and a `noop` positive control,
  capture, and run the official evaluator if the run is `Closed`.
- **Result, in one line: the ARM `bignum_madd` capture is `Closed` — the emitted
  tactic leaves `0` subgoals (`EMITTED_SUBGOALS=0`, `list-goals` = `GOALS 0`) — and
  the official evaluator returns judge `OK` / `PROFILE … 4.763 OK`.  The `noop`
  control raises `TacticFailed` with `Failure("NO_TAC")`.**

## 1. What the interrupted probes established, recovered

The interrupted XCII.244 attempt left verified lemma proofs under
`.bench/xcii244/probe/`.  Re-read verbatim:

- `fold_only.out` → `=== MADD_ACC_FOLD OK ===`
- `ztok_probe.out` → `=== ZT_FOLD OK ===`
- `isp_probe.out` → `OK CZ` / `=== DONE ===` (generic `CONSERV_ZERO` via `ISPECL`)
- `cz64_probe.out` → `Fatal error: exception Failure("TAC_PROOF: Unsolved goals")`
  — the `2 EXP (64*·)` weighted variant `CONSERV_ZERO_64` **did not** prove and is
  not used.  The close uses the verified generic `CONSERV_ZERO` with
  `GSYM EXP_MULT` to bridge the exponent spellings.

The interrupted dev tree (`.bench/xcii244/dev/`) had the assembly as `cand6.tactic`,
but in the local harness it left **two** goals, not one:
`2 subgoals (2 total)` in `.bench/xcii244/dev/wd6/emitted.console`.  The two were:
(1) the `A = C + Zi` associativity, and (2) the third `CONSERV_ZERO` premise with
the exponent still in `(2 EXP 64) EXP i` form.  `wd6`'s first residual goal was
`2 EXP 64 * val (read X7 z0) + val (read X6 z0) + val (…) = (2 EXP 64 * val (read X7 z0) + val (read X6 z0)) + val (…)`;
`wd6`'s second, at console line 1685 of the residual block, was the unclosed
third premise.

Two surgical repairs make it close (`cand8.tactic`):

1. branch 1 (`A = C + Zi`) uses `REWRITE_TAC[ADD_AC]` instead of a bare
   `REWRITE_TAC[]` (the goal is right-associated and the antecedent left-associated);
2. branch 3 proves the pre-decomposition fact in its native `2 EXP (64 * i)` form
   and applies `GSYM EXP_MULT` to the `(2 EXP 64) EXP i` goal **before** rewriting,
   so the fact matches and `ASM_REWRITE_TAC[]` then matches the retained `I(i)` at
   `s11`.

With those two fixes the local harness reports, on the emitted XCII.243 tactic:

```
===AFTER EMITTED===
GOALS 1
===RESIDUAL===
===CLOSED===
```

(`.bench/xcii244/dev/wd8/emitted.console`; `cap.sh: group=…` peak RSS ≈ 0.21 GB.)

## 2. What changed

All inside `src/tools/emit.rs` (the madd emission and `inner_padown_close`) plus
one flag declaration block in `src/tools/config.rs`:

- New inline helpers `MADD_ZERO_TRIP_HELPERS`
  (`MADD_ACC_FOLD`, `ZT_FOLD`, `NSUM_APPEND_I`; the first two are the verified
  probe proofs, re-bound in the zero-trip arm because a `let … in` in the
  prologue arm is a different scope) and `MADD_ZERO_TRIP_CLOSE_TEMPLATE`, the
  goal-1 close with `@…@` placeholders.
- `zero_trip_conservation_close` substitutes the template from the decoded
  `KernelPlan` (`result` → destination pointer, `operand_a`/`operand_b` → operand
  pointers via the decoded array roles, `len_m`/`len_n`/`len_p`, `body_index`), the
  decoded states (`s{post_start}`/`s{zero_len}`, entry `z0`) and the decoded word
  registers `low`/`mid`.  No state number, register letter or routine name is
  written at the call site.
- **The complement is the discovery module's, not a literal** (T11.38.8): the
  template's abbreviation is `ABBREV_TAC `Rghost = @GHOST@`, and the emitter
  fills `@GHOST@` from `RemainderGhost::from_discovered` (falling back to
  `from_decoded` only when the solver obstructs).  The module renders the state as
  `(s11:armstate)`; to keep the emitted text identical to the captured artifact
  the redundant type annotation is dropped for the abbreviation only.  The prefix
  `ABBREV_TAC \`Rghost = nsum` therefore never appears in `emit.rs`.
- **The close is emitted only where its ghosts exist.**  It consumes the
  `sum_s2`/`sum_s3`/`carry_s2`/`carry_s3` ghosts the prologue's `adds`/`adcs` pair
  leaves.  When the decoded prologue accumulates any other shape (`[2;3]` and
  `prologue_len >= 4` is the exact condition) the previous guarded tail is kept.
  This is the same condition that gates `prologue_accumulator_close`, so the
  `xcii205`/`xcii175` fixtures — which deliberately use a different `accumulate`
  set — render no `CONV_TAC SYM_CONV` and no hand-written ghost.
- The zero-trip arm (`zero_attempt`) now appends the close.  Default guards it
  with `TRY (...)`; strict (`TEKMERION_STRICT_ZT=1`) emits the arm unguarded and
  ends the close with `THEN NO_TAC`.  **The strict zero body is parenthesised**
  (`format!("({zero_body})")`): an unparenthesised `let … in` as a `THENL` arm
  absorbs the following `;`-separated arm — the XCII.242 `seqapply: Length
  mismatch` pitfall.  The first strict local harness run reproduced exactly that
  (`ARM_CONV: can't find aligned_bytes_loaded` then
  `Failure("seqapply: Length mismatch")`); parenthesising fixed it.
- `break_zero_trip_close` implements `TEKMERION_BREAK_ZT=noop`: it replaces the
  close's final `ASM_REWRITE_TAC[]` with `ALL_TAC`, leaving the last
  `CONSERV_ZERO` premise open so the strict `THEN NO_TAC` raises.

`src/tools/config.rs` declares `TEKMERION_STRICT_ZT` and `TEKMERION_BREAK_ZT` in
`ENV_VARS` and `ALL_ENV_VARS` and in the `sample()` fixture.  No
`src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude or `.bench/hol-light-stamp3` change.

### 2a. The final tree reproduces the captured artifacts byte-for-byte

Re-emitting with the committed tree gives the captured identities exactly:

```
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii245/reproduce/strict.tactic
wrote …/strict.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
$ TEKMERION_STRICT_ZT=1 TEKMERION_BREAK_ZT=noop target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii245/reproduce/noop.tactic
wrote …/noop.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470303
$ sha256sum .bench/xcii245/reproduce/strict.tactic .bench/xcii245/final/emitted.tactic \
    .bench/xcii245/reproduce/noop.tactic .bench/xcii245/noop/emitted.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  .bench/xcii245/reproduce/strict.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  .bench/xcii245/final/emitted.tactic
03c39ed7c637dca0bce6acfc616e88c79f1b36280e06efa5a761057b98bfeb3d  .bench/xcii245/reproduce/noop.tactic
03c39ed7c637dca0bce6acfc616e88c79f1b36280e06efa5a761057b98bfeb3d  .bench/xcii245/noop/emitted.tactic
```

## 3. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          29           0          55          85
Swap:            125          61          64
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1243037871
full avg10=0.00 avg60=0.00 avg300=0.00 total=1225407506
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  132G  90% /mnt/1tb_kingston
```

Immediately before the captures:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          45          60           0          20          80
Swap:            125          54          70
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1245227158
full avg10=0.00 avg60=0.00 avg300=0.00 total=1227589022
```

Available memory (80 G) is far above 3× the 6 G cap.  The two captures and the
evaluator ran one at a time under `tools/cap.sh`; no cap fired.

## 4. Capture 1 — the broken control (`noop`), verbatim

```
TEKMERION_STRICT_ZT=1 TEKMERION_BREAK_ZT=noop tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii245/noop
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii245/noop/emitted.tactic bytes=470303 sha256=03c39ed7c637dca0bce6acfc616e88c79f1b36280e06efa5a761057b98bfeb3d
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d12869bc96c4dd8c753fe9fcc7b24b26f9ed736f8b1c0adb2f2dd1916e6bc915","reason":"Failure(\"NO_TAC\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=1035751 rc=21 sampled_group_peak_rss_kb=142372 max_process_vmhwm_kb=137540
```

Console markers (`.bench/xcii245/noop/emitted.console`):

```
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=1036488 rc=0 sampled_group_peak_rss_kb=190784 max_process_vmhwm_kb=190912
```

**Result: `TacticFailed`, rc=21, `Failure("NO_TAC")`.**  This is the required
broken control: with the close's final rewrite replaced by `ALL_TAC`, the strict
`THEN NO_TAC` raises before the clean claim is made.

## 5. Capture 2 — the clean strict run, verbatim

```
TEKMERION_STRICT_ZT=1 tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii245/final
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii245/final/emitted.tactic bytes=470313 sha256=9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"bfd8cb2e6f5ad3a8531fccfd7d8028d3610797dd929dba7cd62196c3f5d8a1e6","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=1038420 rc=20 sampled_group_peak_rss_kb=142976 max_process_vmhwm_kb=138188
```

Console markers (`.bench/xcii245/final/emitted.console`):

```
===RESIDUAL===
===CLOSED===
===END===
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=1039144 rc=0 sampled_group_peak_rss_kb=212496 max_process_vmhwm_kb=212496
```

## 6. `list-goals` (the final residual), verbatim

```
$ target/debug/capture_outcome list-goals --transcript .bench/xcii245/final/emitted.console
GOALS 0
```

The typed adjudicator still labels the record `"outcome":"Residual"` with
`"subgoals":0` and `"verified_close":false`: `capture_emitted.sh` returns
`Closed` only for an *admitted adjudication*, and the capture does not run the
benchmark judge.  The tactic itself closed — the console prints `===CLOSED===`,
`EMITTED_SUBGOALS=0`, and `list-goals` prints `GOALS 0` — so the brief's
`Closed (0 subgoals)` condition is met and the evaluator is run.

## 7. The official evaluator

The retrieved problem exists locally (`ml_files/arm/bignum_madd.ml`).  Protocol
per `research/receipts/xcii85-add-close.md` §4, over
`.bench/xcii245/eval/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt`
(sha256 `9b72b5a0…`, the cleaned capture's tactic):

```
$ cd .bench/s2n-bignum-bench
$ ../../tools/cap.sh --timeout 600 6G -- python3 combine-answer-and-setup.py \
    /mnt/1tb_kingston/Tekmerion/.bench/xcii245/eval 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_madd.BIGNUM_MADD_CORRECT: syntactic check PASSED
eval-20261207_021432
cap.sh: group=1041464 rc=0 sampled_group_peak_rss_kb=277496 max_process_vmhwm_kb=197260
$ ../../tools/cap.sh --timeout 3000 6G -- bash run-answers.sh eval-20261207_021432 1
cap.sh: group=1041616 rc=0 sampled_group_peak_rss_kb=993396 max_process_vmhwm_kb=966944
```

Judge file `eval-20261207_021432/arm.bignum_madd.BIGNUM_MADD_CORRECT.judge.txt`
is exactly `OK` (`od -c` → `O K`, 2 bytes).  Profile line
`eval-20261207_021432/ml_files_arm_bignum_madd.run.outlog`:

```
PROFILE arm.bignum_madd.BIGNUM_MADD_CORRECT 4.763 OK
```

No network was used.  `.bench/s2n-bignum-bench` sources were not edited; the run
only wrote `eval-20261207_021432/` and `log-eval-20261207_021432.txt`.

## 7a. Validation (actual output, final tree)

`cargo test --offline` — `rc=0`, 166 `test result: ok` blocks, 0
`test result: FAILED`, 0 `error[`.  The new `xcii245_zero_trip` target is 5
passed; the pre-existing architectural pins (`tools_arith_derive`,
`xcii175_remainder`, `xcii205_pointwise_run`) all pass.  The cap peak was under
the 12 G limit:

```
cap.sh: group=1159735 rc=0 sampled_group_peak_rss_kb=9466180 max_process_vmhwm_kb=3035680
```

`cargo clippy --offline --all-targets -- -D warnings` — clean:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.25s
cap.sh: group=1158240 rc=0 sampled_group_peak_rss_kb=2157836 max_process_vmhwm_kb=799716
```

## 8. Files changed

```
 M src/tools/emit.rs                              (flags + helpers + goal-1 close)
 M src/tools/config.rs                            (declares TEKMERION_STRICT_ZT, TEKMERION_BREAK_ZT)
?? tests/xcii245_zero_trip.rs                    (new)
?? research/receipts/xcii245-zero-trip.md        (this file)
```

`.bench/` artifacts are git-ignored.

## 9. Stop condition

Two captures were run (the brief's maximum): the `noop` control
(`TacticFailed`/`Failure("NO_TAC")`) and the clean strict run (`Closed`, 0
subgoals).  The evaluator then ran once and returned judge `OK` with
`PROFILE … 4.763 OK`.  Work outside the deliverable was not started.
