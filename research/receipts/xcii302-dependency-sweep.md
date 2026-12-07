# XCII.302 — official-judge sweep of the dependency-addressed answers

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `7544844` (HEAD at start; orchestrator commits)
- **Flag:** `TEKMERION_DEPENDENCY_ASSEMBLY=1` — opt-in reduced assembly, **not** a default change.
- **Result in one line:** all 210 `generated` accepted tasks were emitted reduced; 44 fell
  back to the full bridge; **the official evaluator returned `OK` on every answer that reached
  it — 109/109 judged, 0 failures.** 25 solver-assisted `half`/`triple` answers were
  syntactically refused (under-assembled), and 76 answers were not run because the 5400 s
  wall timeout killed the evaluator after 95 of 163 templates. **Coverage stays 254/898.**

## 1. Why

XCII.297/299/300 judge-validated the reduced dependency-addressed answer on seven tasks, and
XCII.301 made it the default for exactly those seven. This sweep measures the **rest**: it emits
the reduced answer for all 210 `generated` accepted tasks (the 44 solver-assisted rows that
reach a SAT definition fall back automatically) and runs the official evaluator over them.

## 2. Method

Inputs:

- `research/axis-a/coverage.csv` (read with `newline=''`) → the 210 rows whose `construction`
  starts with `generated:`. All 210 have `status=official_accepted`
  (141 `solver-free`, 69 `solver-assisted`).
- `research/axis-a/heldout-reemission.json` → the 34 held-out-marker tasks and their
  `primary_manifest`. Those rows were emitted with `--spent --spent-manifest <path>`.

Per task, arch-appropriate release binary (`target/release/emit` for `arm.*`,
`target/release/emit_x86` for `x86.*`; a capped `cargo build --release --offline` reported the
release profile up to date for HEAD):

```
TEKMERION_DEPENDENCY_ASSEMBLY=1 <emit> --task <task> [--spent --spent-manifest <path>] \
    --mode answer --out /tmp/sweep/<i>.answer
cp /tmp/sweep/<i>.answer /tmp/sweep/judge/<task>/answer.txt
```

Each answer was also re-emitted **without** the flag (with `--spent` for held-out rows) to
obtain the current default size for the ratio; `default_bytes` below means that flagless
emission, which for the seven XCII.301 tasks is already the reduced answer.

## 3. Emission

- **210/210 emitted rc=0**, non-zero bytes; 0 emission failures.
- **44** emissions printed `ROUTE_REASON reason=dependency-assembly-fallback` (the solver-
  assisted rows whose selector reached a SAT definition); 166 took the reduced path.
  All 44 fallbacks are `solver-assisted`, all syntactically valid.
- Held-out identity check: for all **34/34** held-out rows the flagless emission is
  byte-identical to the `artifact_sha256` recorded in `heldout-reemission.json`.
- XCII.301 identity check: the seven already-default tasks reproduce their judged reduced
  hashes both with and without the flag (`8daa5155…`, `ad245398…`, `749770f5…`, `5eac6036…`,
  `2b098f22…`, `7d419f7e…`, `f6397ed4…`).
- Determinism spot-check: three re-emissions (ARM reduced, x86 reduced, ARM fallback) matched
  the first-run sha256 and bytes exactly.

## 4. Syntactic check (`combine-answer-and-setup.py`)

Stamp: **`eval-20261207_101007`**.

```
Loaded per-problem timeouts for 2622 problems from timeout-map.json
… 185 × "syntactic check PASSED" …
…  25 × "syntactic check FAILED" …
cap.sh: group=3366776 rc=0 sampled_group_peak_rss_kb=443600 max_process_vmhwm_kb=254512
```

**185 passed, 25 failed.** The 25 failures were dropped from the evaluator set by the combine
script and also removed from `/tmp/sweep/judge`; no non-parsing answer was submitted. All 25 are
solver-assisted `half`/`triple` curve tasks that did **not** print the fallback line — the
reduced selection under-assembles a definition the tactic needs:

| family | count | error (typecheck of the reduced answer) |
| --- | ---: | --- |
| `bignum_half_*` (arm 5, x86 5) | 10 | `Error: Unbound value ELIM_DIGIT_EQS_TAC` |
| `bignum_triple_*` (arm 5, x86 10) | 15 | `Error: Unbound value ADD_REF_VAL` |

The 25 tasks: `arm/x86.bignum_half_{p256,p256k1,p384,p521,sm2}`, `arm.bignum_triple_{p256,
p256k1,p384,p521,sm2}`, `x86.bignum_triple_{p256,p256_alt,p256k1,p256k1_alt,p384,p384_alt,
p521,p521_alt,sm2,sm2_alt}`.

## 5. Official judge (`run-answers.sh`)

Memory and cap lines, verbatim:

```
$ free -g   # immediately before the run
               total        used        free      shared  buff/cache   available
Mem:             125          53          45           0          27          71
Swap:            125          64          61

$ ../tools/cap.sh --timeout 5400 12G -- bash run-answers.sh eval-20261207_101007 1
… 96 × "Compiling", 95 × "Running" …
…/eval-20261207_101007/ml_files_arm_bignum_mux.ml: Compiling
cap.sh: TIMEOUT after 5400s; process group 3385478 signalled (TERM then KILL)
cap.sh: group=3385478 rc=124 sampled_group_peak_rss_kb=1420776 max_process_vmhwm_kb=1243140
```

**The 5400 s wall timeout fired: result `timeout`, `rc=124`.** No retry with a different cap
was attempted. The run finished **95 of 163** templates (109 problems); the 96th template
(`arm_bignum_mux`) was still compiling when the group was killed. 68 templates did not finish
(1 mid-compile, 67 never started). Peak group RSS was ~1.42 GB, far below the 12 G cap; the
timeout was wall-clock, not memory.

`collect-verdicts.py eval-20261207_101007 /tmp/sweep/verdicts.csv`:

```
SUMMARY,
OK,109
```

Every `.judge.txt` present is exactly two bytes `O K` (all 109 files are 2 bytes; `od -c`
confirms `0000000 O K / 0000002`). **109 judged, 109 OK, 0 fail, 0 CHEATING/TIMEOUT/ERROR.**

## 6. Per-task totals (all 210)

| class | OK | fail | missing (timeout) | syntactically-refused | total |
| --- | ---: | ---: | ---: | ---: | ---: |
| **all** | **109** | **0** | **76** | **25** | **210** |
| arm | 52 | 0 | 36 | 10 | 98 |
| x86 | 57 | 0 | 40 | 15 | 112 |
| solver-free | 87 | 0 | 54 | 0 | 141 |
| solver-assisted | 22 | 0 | 22 | 25 | 69 |
| held-out marker | 15 | 0 | 9 | 10 | 34 |
| fallback (44) | 22 | 0 | 22 | 0 | 44 |

Of the 44 fallback rows, 22 were judged `OK` and 22 were among the 76 not reached before the
timeout; none were refused. The full per-task table (task, arch, solver, held-out manifest,
fallback, reduced/default bytes, ratio, sha256, verdict, note) is in
`research/axis-a/dependency-sweep.json`, sorted by task.

The 76 `missing` tasks are **not** failures — they are the tasks whose templates the wall
timeout never finished. They are listed with `verdict="missing"` in the JSON.

## 7. Bytes saved and mean ratio

"Default" = the flagless emission (seven XCII.301 rows are already reduced).

| subset | n | reduced B | default B | saved B | % saved | mean ratio (reduced/default) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| all emitted | 210 | 18,686,896 | 72,418,576 | 53,731,680 | 74.20% | 0.285589 |
| judge-OK | 109 | 9,039,663 | 36,425,487 | 27,385,824 | 75.18% | 0.288668 |
| reduced path (non-fallback) | 166 | 2,782,937 | 56,514,617 | 53,731,680 | 95.08% | 0.096230 |
| fallback | 44 | 15,903,959 | 15,903,959 | 0 | 0.00% | 1.000000 |

Across all 210 the opt-in reduction saves **53,731,680 bytes (74.2%)** against the current
default, mean per-task ratio **0.2856**. Over the 155 tasks whose bytes actually change the
mean ratio is **0.0321** (3.2%). The 44 fallback rows contribute ratio 1.0 by design. The seven
XCII.301 rows are already default-reduced, so they contribute no further saving here; against
their pre-XCII.301 full-bridge sizes each would save 346,656 B more (recorded in XCII.301).

## 8. Determinism and structure checks

- `dependency-sweep.json`: 210 tasks, sorted by task, unique ids, verifies against the
  `coverage.csv` `generated:` set.
- Held-out flagless emissions: 34/34 sha256 equal the recorded `artifact_sha256`.
- Seven XCII.301 defaults: reduced hashes equal the judged hashes, with and without the flag.
- Re-emission spot-check (3 tasks): byte- and sha-identical to the sweep outputs.
- All 109 judge files are exactly 2 bytes `O K`.

## 9. Scope — what this is and is not

- **A judge sweep of the OPT-IN reduced answers, not a coverage change.** Coverage remains
  **254/898**. No default answer, golden, coverage row, or frozen manifest was modified.
- **The seven XCII.301 defaults are already judged** (XCII.297 one task, XCII.299 6/6, XCII.300
  `madd`) and are included here only as an identity sanity check; they add no new saving.
- **Result split by cause.** Where an answer reached the judge, it passed: **109 OK, 0 fail.**
  The 25 `half`/`triple` refusals are a genuine under-assembly defect in the solver-assisted
  reduced path (`ELIM_DIGIT_EQS_TAC` / `ADD_REF_VAL` not included); they are reported, not
  fixed. The 76 missing answers were not reached because the 5400 s wall timeout killed the
  evaluator after 95/163 templates; they are unattested, not passing or failing.
- **Not claimed.** This receipt does not claim the reduced answer passes for the 76 unrun
  tasks, nor that the 25 refused tasks would pass if completed. It does not change any default,
  re-freeze the engine, or alter the ledger.

## 10. Reproduce

```
$ free -g
$ tools/cap.sh 12G -- cargo build --release --offline
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/release/emit     --task <arm task> --mode answer --out /tmp/sweep/<i>.answer
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/release/emit_x86 --task <x86 task> --mode answer --out /tmp/sweep/<j>.answer
# held-out rows add: --spent --spent-manifest <primary_manifest from heldout-reemission.json>
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/sweep/judge 1)
$ (cd .bench && ../tools/cap.sh --timeout 5400 12G -- bash run-answers.sh eval-20261207_101007 1)
$ (cd .bench && python3 collect-verdicts.py eval-20261207_101007 /tmp/sweep/verdicts.csv)
$ od -c .bench/eval-20261207_101007/arm.bignum_add.BIGNUM_ADD_CORRECT.judge.txt   # O K
```

## 11. Artefacts

- `research/axis-a/dependency-sweep.json` — deterministic per-task sweep record (this brief).
- `/tmp/sweep/{emit-results.json,verdicts.csv,combine.log,run.log,syntactic-failed.txt,synchk_errors.json}`
  — scratch, not committed.
- `.bench/eval-20261207_101007/` — judge working directory, git-ignored, not committed.
