# XCII.592 — official evaluator: `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT`

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `d4e7e34` (not switched; no commit, no push).
- Evaluator: the unmodified `.bench/s2n-bignum-bench/` (`combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`).
- Exposure: **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`); this is not a sealed evaluation.
- Answer: the XCII.591 capture answer, byte-identical:
  `.bench/xcii591/workdirs/arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT/answer.fed`
  sha256 `be8a69448688166520ccb35ab61a5e50cd9a93a8d45d1fcaac3d22d1f3942958`.
- Exec constructor: `ARM_MK_EXEC_RULE`.

## Run

Work dir `work-xcii592/arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT/answer.txt` (copy of `answer.fed`).

```console
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii592 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT: syntactic check PASSED
eval-20261213_165643

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_165643 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_165643/ml_files_arm_bignum_optneg_sm2.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_165643/ml_files_arm_bignum_optneg_sm2.ml: Running
cap.sh: group=305519 rc=0 sampled_group_peak_rss_kb=782908 max_process_vmhwm_kb=742944
```

Note: the four tasks shared one combine/run invocation with `num_cores=1`;
the suite ran the four `.ml` units strictly sequentially (one HOL process at a
time). The `cap.sh` peak line is the batch maximum.

## Verdict

```console
$ cat eval-20261213_165643/arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT.judge.txt
OK
$ wc -c < eval-20261213_165643/ml_files_arm_bignum_optneg_sm2.run.errlog
0
$ grep '^PROFILE' eval-20261213_165643/ml_files_arm_bignum_optneg_sm2.run.outlog
PROFILE arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0.218 OK
```

**Verdict `OK`**, exit `0`, empty stderr log (`run.errlog` = 0 bytes).
Recorded in `research/receipts/xcii592-official-eval-optneg-sm2.csv`
(frozen `Problem,Verdict` format) and this file.
