# XCII.593 — official evaluator: `x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT`

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `9923a75` (not switched; no commit, no push).
- Evaluator: the unmodified `.bench/s2n-bignum-bench/` (`combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`).
- Exposure: **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`); this is not a sealed evaluation.
- Answer: re-emitted at HEAD with the **release** emitter `target/release/emit_x86` (sha256 `7fbbeb007b950bf4828a1d49473201c4ca3c3b15bc0acea566128139a7147679`), bytes
  `.bench/xcii593/answers/x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT.txt` sha256 `7263155c835c6bf638d1c4b3847b6a7be1ae0b6c3e24859025abe95cddc2f491`.
- Exec constructor: `X86_MK_CORE_EXEC_RULE`.

## Run

Work dir `work-xcii593/x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT/answer.txt` (copy of the release emission).

```console
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii593 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT: syntactic check PASSED
eval-20261213_171546
cap.sh: group=347256 rc=0 sampled_group_peak_rss_kb=273560 max_process_vmhwm_kb=182744

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_171546 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_171546/ml_files_x86_bignum_optneg_sm2.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_171546/ml_files_x86_bignum_optneg_sm2.ml: Running
cap.sh: group=347384 rc=0 sampled_group_peak_rss_kb=758892 max_process_vmhwm_kb=742352
```

## Verdict

```console
$ cat eval-20261213_171546/x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT.judge.txt
OK
$ wc -c < eval-20261213_171546/ml_files_x86_bignum_optneg_sm2.run.errlog
0
$ grep '^PROFILE' eval-20261213_171546/ml_files_x86_bignum_optneg_sm2.run.outlog
PROFILE x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0.558 OK
```

**Verdict `OK`**, exit `0`, empty stderr log (`run.errlog` = 0 bytes).
Recorded in `research/receipts/xcii593-official-eval-optneg-sm2.csv` (frozen
`Problem,Verdict` format) and this file.
