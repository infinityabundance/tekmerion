# XCII.297 — opt-in dependency-addressed judged answer (T11.49.10.1 prototype)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `e22e29c` (checked out; the orchestrator commits)
- **Flag:** `TEKMERION_DEPENDENCY_ASSEMBLY=1` — opt-in only, never a default.
- **Result in one line:** with the flag on, the `arm.bignum_add` answer shrinks
  from **376129 B** (`fec6d538…`) to **29473 B** (`8daa5155…`, 7.8359 %), carrying
  the **identical raw tactic** (29310 B) with the full bridge/CSAT library dropped;
  that reduced answer **closes in the stamped HOL kernel** (`===CLOSED===`,
  `EMITTED_SUBGOALS=0`) and the official judge returns **`OK`** on a one-task
  scoped run. With the flag unset every default answer is byte-identical
  (ARM add `fec6d538…`, x86 add `04a6a56e…`, ARM madd `9b72b5a0…`). Coverage is
  unchanged at **254/898**.

## 1. Why

XCII.295 (`research/axis-a/bridge-dependencies.json`) measured that **162 of the
166** selector-accepted generated answers reach **zero** `tools/bridge.ml`
phrases (`accepted_count=166`, `nonzero_kept_count=4`, `refused_count=44`,
`task_count=210`); the judged artefact nevertheless still inlines the full 346
phrases / 311,243 B. `inlined_answer_solver_free` already applies the dependency
selector, but the emitter used it only for the algebraic tactic family. This
prototype makes the reduced assembly available per-emission, behind a flag.

## 2. The change (flag-gated, default byte-identical)

`src/tools/emit.rs`:

- `pub const DEPENDENCY_ASSEMBLY_ENV: &str = "TEKMERION_DEPENDENCY_ASSEMBLY";`
- `pub fn dependency_assembly_requested() -> bool` — `== Some("1")`, exactly the
  `strict_cert_flag` shape; unset and every other value are off.
- New `fn assemble_judged_answer(tactic, repo)`, used by both the ARM and x86
  `--mode answer` sites. Its first branch is the previous logic unchanged
  (`tactic_is_algebraic` → `inlined_answer_solver_free`). When the flag is on and
  the tactic is not algebraic, it tries `inlined_answer_solver_free`; a SAT-free
  selection returns the reduced answer, and a selection that reaches a SAT
  definition falls back to `inlined_answer` and prints
  `ROUTE_REASON reason=dependency-assembly-fallback detail=…`. A solver-assisted
  answer can therefore never fail because of the flag.

`src/tools/config.rs` registers the new variable in `ENV_VARS`, `ALL_ENV_VARS`
and the `sample()` fixture, so `declared_binary_vars_match_the_source` (which
greps `src/` for `TEKMERION_*` reads) stays closed.

`solver_free_close_default` is untouched; the default branch is byte-identical.

```
$ git diff --stat
 src/tools/config.rs |  3 +++
 src/tools/emit.rs   | 46 ++++++++++++++++++++++++++++++++++++----------
 2 files changed, 39 insertions(+), 10 deletions(-)
```

## 3. Demonstration on `arm.bignum_add`

`arm.bignum_add.BIGNUM_ADD_CORRECT` is in the "otherwise" group; its census row
is `kept_phrases=0`, `kept_bytes=0`, `refused=null`.

```
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/add_default.answer
wrote /tmp/add_default.answer mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT \
    --mode answer --out /tmp/add_dep.answer
wrote /tmp/add_dep.answer mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=29473
```

| artefact | bytes | sha256 |
| --- | ---: | --- |
| default | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| dependency (`=1`) | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` |

Ratio `29473 / 376129 = 0.078359` (**7.8359 %** of the default; 92.16 % smaller).

**Raw tactic unchanged.** Extracting the wrapped tactic from both files gives
**29310 B** in each and the two are byte-equal. The only difference is the
inlined library: the default contains `CSAT`, `cadical`, `BRIDGE_CSAT` and
`csat_lib`; the reduced answer contains none of them. The default golden
`fec6d538…` (376129 B) is unchanged.

## 4. Solver-assisted fallback

A selector-refusing row (`refused` in the census) was emitted both ways:

```
$ target/debug/emit --task arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT --mode answer --out /tmp/p256_default.answer   # rc=0
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/debug/emit --task arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT \
    --mode answer --out /tmp/p256_dep.answer                                                                          # rc=0
ROUTE_REASON reason=dependency-assembly-fallback detail=solver-free bridge reached a SAT definition in phrase 60:
```

Both files are `379757` B with sha256
`c1f2a4bcf2aaebc371aa4ba0bcc09851a24b0499bd3bd0d1d545035bbd9c5305`; the flagged
run did **not** error and produced the default bytes, plus the recorded fallback.

## 5. HOL close on the reduced answer (one capture)

The capture harness emits its own `--mode answer` tactic (inheriting the flag),
so `TEKMERION_DEPENDENCY_ASSEMBLY=1` makes it emit and capture the reduced
answer; the emitted file matched `/tmp/add_dep.answer` (`8daa5155…`, 29473 B).

Pre-run memory (`free -g`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          52          58           0          14          72
Swap:            125          62          62
```

```
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 tools/capture_emitted.sh \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_add.o \
    --query .bench/xcii156/anchors/arm_add/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt \
    --workdir /tmp/xcii297-add-dep
…
wrote /tmp/xcii297-add-dep/emitted.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=29473
emitted tactic: /tmp/xcii297-add-dep/emitted.tactic bytes=29473 sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
…
CAPTURE_PROBLEM_ID=3ac562f1f4d8a9e90a6c4a959e3bda2a1f0d01be2c31f03694c5d6fed5b2eace
CAPTURE_ATTEMPT_ID=075ba0f4763c4fff86a8c7e8be05cdee4149f46b3e7f5f6324870828d0f42ced
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3255044 rc=0 sampled_group_peak_rss_kb=198932 max_process_vmhwm_kb=198932
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3ac562f1f4d8a9e90a6c4a959e3bda2a1f0d01be2c31f03694c5d6fed5b2eace","attempt":"075ba0f4763c4fff86a8c7e8be05cdee4149f46b3e7f5f6324870828d0f42ced","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
```

The in-kernel marker is `===CLOSED===` and the residual count is `0`; the
capture process exited `rc=0`. As in XCII.263 §4.1, `capture_outcome` types this
as `Residual` with `subgoals=0` (not `Closed`) because the emitted flow supplied
no structured verdict or independent adjudication — a zero-goal residual is never
promoted to a close on its own. The decisive facts are `===CLOSED===` and
`EMITTED_SUBGOALS=0`. The reduced answer **closed**.

## 6. Optional official judge (scoped to one task)

Scope: a one-problem directory
`/tmp/xcii297-judge/arm.bignum_add.BIGNUM_ADD_CORRECT/answer.txt` (= the reduced
answer). `combine-answer-and-setup.py` processes only that subdir; it writes a new
timestamped `eval-*` directory under `.bench/` and does not modify the frozen
manifests.

```
$ (cd .bench) ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii297-judge 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_add.BIGNUM_ADD_CORRECT: syntactic check PASSED
eval-20261207_094059
cap.sh: group=3255784 rc=0 sampled_group_peak_rss_kb=302996 max_process_vmhwm_kb=194324

$ (cd .bench) ../tools/cap.sh --timeout 1800 12G -- bash run-answers.sh eval-20261207_094059 1
…/eval-20261207_094059/ml_files_arm_bignum_add.ml: Compiling
…/eval-20261207_094059/ml_files_arm_bignum_add.ml: Running
cap.sh: group=3255928 rc=0 sampled_group_peak_rss_kb=754212 max_process_vmhwm_kb=698740

$ (cd .bench) python3 collect-verdicts.py eval-20261207_094059 /tmp/xcii297-verdicts.csv
$ cat .bench/eval-20261207_094059/arm.bignum_add.BIGNUM_ADD_CORRECT.judge.txt
OK
```

CSV: `arm.bignum_add.BIGNUM_ADD_CORRECT,OK` (`SUMMARY OK,1`). `judge: OK`.

## 7. Default goldens (flag unset)

```
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/add_default.answer
376129  fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/x86_add_default.answer
372319  04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/arm_madd_strictzt.answer
470313  9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0
```

All three match the published identities exactly. (The x86 golden is emitted by
`emit_x86`, and the madd golden by `TEKMERION_STRICT_ZT=1`, as recorded in
`research/receipts/xcii245-zero-trip.md` and `research/axis-a/current-emission.csv`.)

## 8. Validation (actual)

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.96s
cap.sh: group=3251693 rc=0 sampled_group_peak_rss_kb=5160556 max_process_vmhwm_kb=1726592

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
rc=0
  test result: lines = 183, all `ok`, 0 failed, 0 error; 1723 `passed` in total
cap.sh: group=3271191 rc=0 sampled_group_peak_rss_kb=4028032 max_process_vmhwm_kb=1232280

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.83s
cap.sh: group=3285272 rc=0 sampled_group_peak_rss_kb=2688872 max_process_vmhwm_kb=865960

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --tests -- -D warnings
cap.sh: group=3286366 rc=0 sampled_group_peak_rss_kb=79340 max_process_vmhwm_kb=50020
```

The suite reports **183** `test result:` blocks (baseline **183**), **0 FAILED**.
`tools/check_claims.sh tests/xcii263_generic_strict.rs 9` → `OK … cited 9, actual 9`.

## 9. Scope — what this is and is not

- **Prototype, opt-in.** The flag defaults off; `assemble_judged_answer`'s first
  branch is the prior logic, so with `TEKMERION_DEPENDENCY_ASSEMBLY` unset no
  emitted byte changes. `solver_free_close_default` is untouched.
- **Default unchanged.** ARM add `fec6d538…` (376129 B), x86 add `04a6a56e…`
  (372319 B), ARM madd `9b72b5a0…` (470313 B) are byte-identical.
- **Coverage unchanged: 254/898.** No row is admitted or re-bound; no answer,
  golden, ledger, coverage, `frozen.json` or sealed artefact was changed.
- **One task demonstrated.** The reduced assembly and the HOL close/judge are
  shown for `arm.bignum_add` (a zero-phrase row) and the fallback for
  `arm.bignum_add_p256` (a refused row). This is not a sweep of the 162/166
  zero-phrase rows; it does not claim the reduced answer closes for any other
  task.
- **What the judge does not show.** The `OK` is one official evaluator row on the
  reduced `arm.bignum_add` answer; it re-establishes nothing about the other
  answers, and it does not change the dependence of the default path.

## 10. Reproduce

```
$ tools/cap.sh 12G -- cargo build --offline
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/add_default.answer
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT \
    --mode answer --out /tmp/add_dep.answer
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 tools/capture_emitted.sh \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_add.o \
    --query .bench/xcii156/anchors/arm_add/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt \
    --workdir /tmp/xcii297-add-dep
    # rc=0, ===CLOSED===, EMITTED_SUBGOALS=0
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
