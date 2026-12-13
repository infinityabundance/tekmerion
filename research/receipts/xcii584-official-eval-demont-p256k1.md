# XCII.584 — official evaluator verdict for the ARM `demont_p256k1` answer

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `f44c8df` (not switched; no commit, no push)
- **Scope:** run the **unmodified official evaluator** on the ARM Montgomery
  reduction answer `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT`, one
  task per run, and record the verdict. No commit, no branch switch, no
  evaluator/problem/setup edit.
- **Result:** the task returns **`OK`** under the unmodified evaluator
  (`rc=0`, no cap fired, sampled group peak RSS 687 MB).

  | task | verdict | `PROFILE` prove (s) | cap rc | sampled group peak RSS |
  |---|---|---:|---:|---:|
  | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | `OK` | 0.505 | 0 | 686,828 kB |

This is a verdict **about the answer**, not about synthesis: the target is
development-exposed (XCII.583), and this receipt does not by itself make the task
an `official_accepted` ledger row (see XCII.584 integration).

## 1. Inputs — the exact adjudicated bytes

The answer used is the exact bytes XCII.583 emitted and the sealed capture
adjudicated. Digests were re-confirmed from the copy actually fed to the
evaluator, not hand-typed:

```
9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68  answer.txt
```

Source: `.bench/xcii583/capture-arm-p256k1/answer.fed` (sha `9f9847e8…`, 8374 B;
`cmp`-identical to `.bench/xcii583/arm-p256k1.answer`). The file was present; no
re-emission with `target/release/emit` was needed.

## 2. Procedure (one task, one run)

Run from `.bench/s2n-bignum-bench/` (this directory holds `hol-light/`,
`objfiles/`, `problems.json`, `ml_files/`, `combine-answer-and-setup.py`,
`run-answers.sh`):

1. Copy the answer into a fresh single-task work dir as `answer.txt`:
   `work-xcii584-p256k1/<TASK>/answer.txt`.
2. `tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii584-p256k1 1`
   (syntactic check + template generation; prints the `eval-YYYYmmdd_HHMMSS` dir).
3. `tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`.
4. Read `<evaldir>/<TASK>.judge.txt`.

The evaluator files (`combine-answer-and-setup.py`, `run-answers.sh`,
`problems.json`, `ml_files/**`, `synchk.sh`, `objfiles/`) were not modified.

## 3. Verbatim output

### 3.1 Combine (`cap.sh --timeout 3000 12G`, `rc=0`)

```
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT: syntactic check PASSED
eval-20261213_114353
cap.sh: group=3712692 rc=0 sampled_group_peak_rss_kb=223292 max_process_vmhwm_kb=182672
```

### 3.2 Evaluator run (`cap.sh --timeout 3000 12G`, `rc=0`)

```
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_114353/ml_files_arm_bignum_demont_p256k1.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_114353/ml_files_arm_bignum_demont_p256k1.ml: Running
cap.sh: group=3712801 rc=0 sampled_group_peak_rss_kb=686828 max_process_vmhwm_kb=670424
```

### 3.3 Judge / profile

The judge file is exactly the two bytes `O K`; `.run.errlog` is empty (0 bytes).

```
$ od -c eval-20261213_114353/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261213_114353/ml_files_arm_bignum_demont_p256k1.run.outlog
PROFILE arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 0.505 OK
```

## 4. Verdict

**`OK`**, exit status `0`, no cap fired, sampled group peak RSS 687 MB (one HOL
process; `run-answers.sh` invoked with `num-cores = 1`). The verdict is produced by
the evaluator's own `bench_run`: the theorem is proved at the task's original
statement with `s2n_bignum_bench_timed_fun`, and `OK` is emitted only when
`axioms_before = axioms_after` (no axiom inflation). The receipt CSV
`research/receipts/xcii584-official-eval-demont-p256k1.csv` records the `OK` row in
the frozen `Problem,Verdict` format used by `xcii16-official-eval-modp.csv`:

```csv
Problem,Verdict
arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT,OK
```

## 5. Resources

Before the run (`free -g`): **96 GB available** RAM (== the required ≥ 3 × 12 G),
42 GB free disk. The evaluator was wrapped in `tools/cap.sh --timeout 3000 12G`;
no cap fired, one process at a time.

## 6. What was touched

New files only (this receipt and its CSV are the tracked-tree additions):

```
?? research/receipts/xcii584-official-eval-demont-p256k1.csv
?? research/receipts/xcii584-official-eval-demont-p256k1.md
```

New scratch under `.bench/` (git-ignored, uncommitted):
`work-xcii584-p256k1/`, `eval-20261213_114353/`.

Not touched: `TODO.md`, `src/**`, the benchmark's evaluator/problem/setup files,
`.bench/s2n-bignum/**/proofs/**`, `proofs/**`.

## 7. Relationship to XCII.583 and XCII.584

XCII.583 emitted and kernel-checked this same answer in one sealed `--mode answer`
capture (`status=checked`, `conclusion 2805ceee…`, `object 9c7c31bf…`, `hyp=0`,
`frees=0`, `mask=[1,2,3]`). This receipt adds the **unmodified official evaluator**
`OK`. The ledger admission, dependency-closed replay and canonical fold are recorded
in `research/receipts/xcii584-p256k1-coverage.md` and
`research/receipts/xcii584-demont-p256k1-replay.md`.
