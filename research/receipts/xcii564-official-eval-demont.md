# XCII.564 — official evaluator verdicts for the two ARM `demont` answers (`demont_p256`, `demont_sm2`)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, base commit `760eef3` (`760eef38414586fe7b7202bb1da4225bdb2d7161`)
- **Scope:** run the **unmodified official evaluator** on the two ARM Montgomery
  answers, one task per run, and record the verdicts. No commit, no branch
  switch, no evaluator/problem/setup edit.
- **Result:** both tasks return **`OK`** under the unmodified evaluator
  (`rc=0`, no cap fired, peak RSS < 1.1 GB).

  | task | verdict | `PROFILE` prove (s) | cap rc | sampled group peak RSS |
  |---|---|---:|---:|---:|
  | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | `OK` | 1.010 | 0 | 1,062,220 kB |
  | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | `OK` | 1.047 | 0 | 704,400 kB |

These are verdicts **about the answers**, not about synthesis: both targets are
development-exposed, and this receipt does not by itself make either task an
`official_accepted` ledger row (see §5–§6).

## 1. Inputs — the exact adjudicated bytes

The answers used are the exact bytes that were adjudicated. Digests were
re-confirmed from the copies actually fed to the evaluator, not hand-typed:

```
f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638  p256 answer.txt
43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7  sm2  answer.txt
```

Sources:

- p256: `.bench/xcii559/capture-p256/answer.fed` (sha `f9e95c24…`, matches the
  observation certificate).
- sm2: `.bench/xcii558/capture-sm2/answer.fed` (sha `43e574f7…`).

Both files were present; no re-emission with `target/release/emit` was needed.

## 2. Procedure (per task, one task per run)

Run from `.bench/s2n-bignum-bench/` (this directory holds `hol-light/`,
`objfiles/`, `problems.json`, `ml_files/`, `combine-answer-and-setup.py`,
`run-answers.sh`):

1. Copy the answer into a fresh single-task work dir as `answer.txt`:
   `work-xcii564-<task>/<PROBLEM_ID>/answer.txt`.
2. `combine-answer-and-setup.py <workdir> 1` (syntactic check + template
   generation; prints the `eval-YYYYmmdd_HHMMSS` dir).
3. `tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`.
4. Read `<evaldir>/<PROBLEM_ID>.judge.txt`.

The evaluator files (`combine-answer-and-setup.py`, `run-answers.sh`,
`problems.json`, `ml_files/**`, `synchk.sh`, `objfiles/`) were not modified.

## 3. Verbatim output

### 3.1 p256 — `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT`

Combine (`cap.sh` wrapper, `rc=0`):

```
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: syntactic check PASSED
eval-20261213_012724
cap.sh: group=2334416 rc=0 sampled_group_peak_rss_kb=370400 max_process_vmhwm_kb=199352
```

Evaluator run (`tools/cap.sh --timeout 3000 12G`, `rc=0`):

```
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_012724/ml_files_arm_p256_scalarmulbase.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_012724/ml_files_arm_p256_scalarmulbase.ml: Running
cap.sh: group=2334574 rc=0 sampled_group_peak_rss_kb=1062220 max_process_vmhwm_kb=961924
```

Judge / profile (`od -c` shows the judge file is exactly the two bytes `O K`):

```
=== eval-20261213_012724/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.judge.txt ===
OK
PROFILE arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 1.010 OK
```

`.run.errlog` empty (0 bytes).

### 3.2 sm2 — `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT`

Combine (`cap.sh` wrapper, `rc=0`):

```
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT: syntactic check PASSED
eval-20261213_012829
cap.sh: group=2336409 rc=0 sampled_group_peak_rss_kb=246232 max_process_vmhwm_kb=182436
```

Evaluator run (`tools/cap.sh --timeout 3000 12G`, `rc=0`):

```
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_012829/ml_files_arm_bignum_demont_sm2.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_012829/ml_files_arm_bignum_demont_sm2.ml: Running
cap.sh: group=2336514 rc=0 sampled_group_peak_rss_kb=704400 max_process_vmhwm_kb=667440
```

Judge / profile:

```
=== eval-20261213_012829/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.judge.txt ===
OK
PROFILE arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 1.047 OK
```

`.run.errlog` empty (0 bytes).

## 4. Verdicts

Both tasks **`OK`**, exit status `0`, no cap fired. The verdict is produced by
the evaluator's own `bench_run`: the theorem is proved at the task's original
statement with `s2n_bignum_bench_timed_fun`, and `OK` is emitted only when
`axioms_before = axioms_after` (no axiom inflation). This is the unmodified
official judge; the receipt CSV
`research/receipts/xcii564-official-eval-demont.csv` records exactly these two
`OK` rows in the frozen format (`Problem,Verdict`) used by
`xcii16-official-eval-modp.csv`.

## 5. Would `tools/evidence_dimensions.py` accept this receipt as an `official_ok_rows` source? — **No, not without an edit.**

`official_ok_rows()` (`tools/evidence_dimensions.py:5107`) iterates **only** the
hard-coded `VERDICT_RECEIPTS` list (`tools/evidence_dimensions.py:504–545`). The
new file `xcii564-official-eval-demont.csv` is **not** in that list, so the two
demont `OK` rows would be invisible to the tool even though the file exists in
`research/receipts/`.

**Exact code change required (named, NOT made — `tools/**` is a forbidden
write for this task):** add the receipt filename to `VERDICT_RECEIPTS`, e.g.
insert

```python
    "xcii564-official-eval-demont.csv",
```

into the list at `tools/evidence_dimensions.py` (after
`"xcii16-official-eval-modp.csv",` on line 519, or before the closing `]` on
line 545).

Two further caveats, so the effect of that one-line edit is not overstated:

1. **It would not yet move either demont task into the 27-column fold.**
   `main()` folds only `research/axis-a/coverage.csv` rows whose
   `status == "official_accepted"` (`tools/evidence_dimensions.py:8235`). Both
   demont rows are currently `status = "unsupported"`, so `official_ok_rows()`
   containing them changes nothing until the ledger status is also updated.
2. **The list is mirrored.** The comment at `tools/evidence_dimensions.py:502`
   says the list is "kept in step with `tests/axis_a_ledger.rs`", whose own
   hard-coded receipt list (`tests/axis_a_ledger.rs:68–110`) and its
   `csv_ok.len() == 256` assertion would need a matching update. `tests/**` is
   also outside this task's allowed writes.

So the receipt is a correct, frozen-format `OK` source, but the tool will not
consume it until the `VERDICT_RECEIPTS` entry (and the parallel test list) is
added.

## 6. Remaining dependency-closed-replay requirement

Even after the `VERDICT_RECEIPTS` entry existed, full admission still needs a
second, separate input that this task does **not** supply:

- `valid_proof` and `dependency_closed` are `yes` only for a `PASS` row in
  `research/receipts/xcii25-dependency-closed-replay.json` with axiom mask
  `[1,2,3]`, `nhyps=0`, `nfrees=0` (`dependency_dimension()` /
  `REPLAY`, `tools/evidence_dimensions.py:429`).
- That replay file currently has **256 rows and no demont row**; for either
  demont task `dependency_dimension()` would return `unknown` with reason
  `no-replay-row`.

Producing such a row is a separate HOL replay — a kernel-checked, hypothesis-
and-free-variable-clean (mask `[1,2,3]`) re-derivation of each demont theorem —
outside this task's write scope and HOL budget. The complete chain to a
`currently_admissible` demont row is therefore:

1. this receipt's official `OK` verdicts (done here) **→**
2. `VERDICT_RECEIPTS` entry in `tools/evidence_dimensions.py` (+ mirror in
   `tests/axis_a_ledger.rs`) **→**
3. ledger status flip in `research/axis-a/coverage.csv` **→**
4. a `PASS` row per demont task in `xcii25-dependency-closed-replay.json`.

Without steps 2–4 the honest state is unchanged from XCII.559: two
development-exposed, kernel-checked theorems, now with an official `OK`
verdict, but not yet folded as benchmark admissions.

## 7. Resources

Before the runs (`free -g`): **97 GB available** RAM (== the required ≥ 3 × 12 G),
44 GB free disk. Each evaluator run was wrapped in
`tools/cap.sh --timeout 3000 12G`; no cap fired, one process at a time, peak
sampled group RSS 1.06 GB (p256) and 0.70 GB (sm2), far below 12 G. `run-answers.sh`
was invoked with `num-cores = 1`.

## 8. What was touched

Allowed writes only:

```
?? research/receipts/xcii564-official-eval-demont.csv   (new)
?? research/receipts/xcii564-official-eval-demont.md    (new)
```

New scratch under `.bench/` (git-ignored, uncommitted):
`work-xcii564-p256/`, `work-xcii564-sm2/`, `eval-20261213_012724/`,
`eval-20261213_012829/`.

Not touched: `TODO.md`, `src/**`, `tools/**`, `Cargo.*`, the benchmark's
evaluator/problem/setup files, `.bench/s2n-bignum/**/proofs/**`, `proofs/**`.

`git --no-optional-locks status --short` at the end (the two new files are the
only tracked-tree additions; `.bench/` is ignored) and the commit is unchanged
at `760eef38414586fe7b7202bb1da4225bdb2d7161`:

```
?? research/receipts/xcii564-official-eval-demont.csv
?? research/receipts/xcii564-official-eval-demont.md
```

No commit was created and no branch was switched.

## Appendix — exact command lines

```sh
# p256
cd /mnt/1tb_kingston/Tekmerion
mkdir -p .bench/s2n-bignum-bench/work-xcii564-p256/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
cp .bench/xcii559/capture-p256/answer.fed \
   .bench/s2n-bignum-bench/work-xcii564-p256/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT/answer.txt

cd /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii564-p256 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_012724 1
cat eval-20261213_012724/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.judge.txt

# sm2
cd /mnt/1tb_kingston/Tekmerion
mkdir -p .bench/s2n-bignum-bench/work-xcii564-sm2/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
cp .bench/xcii558/capture-sm2/answer.fed \
   .bench/s2n-bignum-bench/work-xcii564-sm2/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT/answer.txt

cd /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii564-sm2 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_012829 1
cat eval-20261213_012829/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.judge.txt
```
