# XCII.594 — official evaluator: `x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT`

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `7597895` (not switched; no commit, no push).
- Evaluator: the unmodified `.bench/s2n-bignum-bench/` (`combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`).
- **The benchmark environment already defines `m_25519` / `n_256k1` / `n_sm2`; the additive `x25_moduli_extra` module is used only for the local capture and is not used here.**
- Exposure: **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`); this is not a sealed evaluation.
- Answer: the XCII.594 capture answer, byte-identical to the XCII.591 emission:
  `.bench/xcii594/workdirs/x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT/answer.fed` sha256 `0d35c1fd6a3d6887bb36bfd7f0982bd50bd071d93e91bd84afae2d141cd4e05e`.
- Exec constructor: `X86_MK_CORE_EXEC_RULE`.

## Run

Work dir `work-xcii594/x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT/answer.txt` (copy of `answer.fed`).

```console
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii594 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT: syntactic check PASSED
eval-20261213_173037

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_173037 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_173037/ml_files_x86_bignum_mod_m25519_4.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_173037/ml_files_x86_bignum_mod_m25519_4.ml: Running
cap.sh: group=372918 rc=0 sampled_group_peak_rss_kb=802252 max_process_vmhwm_kb=743540
```

The six tasks shared one combine/run invocation with `num_cores=1`; the suite
ran the six `.ml` units strictly sequentially (one HOL process at a time).  The
`cap.sh` peak line is the batch maximum.

## Verdict

```console
$ cat eval-20261213_173037/x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT.judge.txt
OK
$ wc -c < eval-20261213_173037/ml_files_x86_bignum_mod_m25519_4.run.errlog
0
$ grep '^PROFILE' eval-20261213_173037/ml_files_x86_bignum_mod_m25519_4.run.outlog
PROFILE x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT 0.498 OK
```

**Verdict `OK`**, exit `0`, empty stderr log (`run.errlog` = 0 bytes).
Recorded in `research/receipts/xcii594-official-eval-x86-m25519-4.csv`
(frozen `Problem,Verdict` format) and this file.
