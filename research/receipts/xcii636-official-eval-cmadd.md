# XCII.636 — official evaluator verdict for the x86 `cmadd` answer (frozen for ledger admission)

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `3282346` (not switched; no commit, no push)
- **Scope:** freeze the **unmodified official evaluator** verdict for
  `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` that XCII.635 obtained
  (`research/receipts/xcii635-cmadd-emitter.md` §5), for the canonical XCII.584
  coverage-admission cycle. The evaluator run itself was performed in XCII.635;
  this receipt re-reads its frozen artefacts and records the verdict. No
  evaluator/problem/setup file was modified.
- **Result:** the task returns **`OK`** under the unmodified evaluator
  (`rc=0`, no cap fired, sampled group peak RSS 1,222,588 kB).

  | task | verdict | `PROFILE` prove (s) | cap rc | sampled group peak RSS |
  |---|---|---:|---:|---:|
  | `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` | `OK` | 54.453 | 0 | 1,222,588 kB |

This is a verdict **about the answer**, not about synthesis: the answer is
emitter-generated (`construction = generated:research/receipts/xcii635-cmadd-emitter.md`).
See XCII.636 integration for the ledger admission and the exposure disclosure.

## 1. Inputs — the exact adjudicated bytes

The answer used is the exact bytes the XCII.635 production emitter emitted and
the XCII.635 sealed capture adjudicated. Digests re-confirmed from the files
actually fed to the evaluator and to the replay generator:

```console
$ sha256sum .bench/xcii635/emitted_final.answer .bench/xcii635/sealed_emitted3/answer.fed \
    .bench/s2n-bignum-bench/work-xcii635-cmadd3/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/answer.txt
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/emitted_final.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/sealed_emitted3/answer.fed
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/s2n-bignum-bench/work-xcii635-cmadd3/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/answer.txt
$ wc -c .bench/xcii635/emitted_final.answer
249701 .bench/xcii635/emitted_final.answer
```

The production emitter reproduces the same bytes from the benchmark
`problems.json` query:

```console
$ target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --mode answer --query .bench/xcii636/problems_query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --out .bench/xcii636/emitted_problems_query.answer
... bytes=249701
$ sha256sum .bench/xcii636/emitted_problems_query.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii636/emitted_problems_query.answer
```

## 2. Procedure (one task, one run)

Run from `.bench/s2n-bignum-bench/` in XCII.635 (unmodified
`combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`,
`ml_files/**`, `objfiles/`):

1. The answer was copied into a fresh single-task work dir as `answer.txt`:
   `work-xcii635-cmadd3/<TASK>/answer.txt` (sha256 `316f7887…`).
2. `tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii635-cmadd3 1`.
3. `tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261215_092026 1`.
4. Read `<evaldir>/<TASK>.judge.txt`.

The evaluator files were not modified.

## 3. Verbatim output (from XCII.635)

### 3.1 Combine (`cap.sh --timeout 3000 12G`, `rc=0`)

```
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT: syntactic check PASSED
eval-20261215_092026
cap.sh: group=3020523 rc=0 sampled_group_peak_rss_kb=329804 max_process_vmhwm_kb=182628
```

### 3.2 Evaluator run (`cap.sh --timeout 3000 12G`, `rc=0`)

```
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261215_092026/ml_files_x86_bignum_cmadd.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261215_092026/ml_files_x86_bignum_cmadd.ml: Running
cap.sh: group=3020687 rc=0 sampled_group_peak_rss_kb=1222588 max_process_vmhwm_kb=1136416
```

### 3.3 Judge / profile

The judge file is exactly the two bytes `O K`; `.run.errlog` is empty (0 bytes).

```
$ od -c eval-20261215_092026/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261215_092026/ml_files_x86_bignum_cmadd.run.outlog
PROFILE x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 54.453 OK
$ wc -c eval-20261215_092026/*.run.errlog
0 eval-20261215_092026/ml_files_x86_bignum_cmadd.run.errlog
```

## 4. Verdict

**`OK`**, exit status `0`, no cap fired, sampled group peak RSS 1.22 GB (one HOL
process; `run-answers.sh` invoked with `num-cores = 1`). The receipt CSV
`research/receipts/xcii636-official-eval-cmadd.csv` records the `OK` row in the
frozen `Problem,Verdict` format:

```csv
Problem,Verdict
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT,OK
```

## 5. Resources

Before the XCII.635 evaluator run (`free -g` in the XCII.635 receipt): 88 GB
available RAM (== the required ≥ 3 × 12 G), 64 GB free disk. The evaluator was
wrapped in `tools/cap.sh --timeout 3000 12G`; no cap fired, one process at a
time. Before the XCII.636 admission work: 85 GB available.

## 6. What was touched

New files (this receipt and its CSV):

```
?? research/receipts/xcii636-official-eval-cmadd.csv
?? research/receipts/xcii636-official-eval-cmadd.md
```

Scratch under `.bench/` (git-ignored): `.bench/xcii636/**`. The XCII.635
scratch `work-xcii635-cmadd3/` and `eval-20261215_092026/` are reused read-only.

Not touched: `TODO.md`, `src/**`, the benchmark's evaluator/problem/setup files,
`proofs/**`.

## 7. Relationship to XCII.635 and XCII.636

XCII.635 emitted and kernel-checked this answer in one sealed `--mode answer`
capture (`status=checked`, `conclusion ee62603c…`, `object 88cf174a…`, `hyp=0`,
`frees=0`, `mask=[1,2,3]`) and ran the unmodified official evaluator (`OK`). This
receipt freezes the evaluator verdict for the ledger admission, dependency-closed
replay and canonical fold recorded in `research/receipts/xcii636-cmadd-coverage.md`.
