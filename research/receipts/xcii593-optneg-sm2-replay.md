# XCII.593 — dependency-closed replay: `x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT`

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `9923a75` (not switched; no commit, no push).
- Exposure: **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`); this is not a sealed evaluation.
- Answer: `.bench/xcii593/workdirs/x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT/answer.fed` (verbatim; the generator digest-gates it before substitution).
- Generator: `.bench/xcii593/gen_x593.py` (adaptation of XCII.592's `gen_x592.py`); module `X593_t_000`; the shared, unmodified XCII.34 harness `run_chunk.sh`.
- Upstream defining file (read mechanically only): `.bench/s2n-bignum/x86/proofs/bignum_optneg_sm2.ml`; the located `_CORRECT` statement equals the benchmark `problems.json` query modulo whitespace. The applied tactic is inserted verbatim as the binding `x593_tac`; no proof text is copied into the tactic. The cheated `ml_files` corpus is never loaded.

## Run (one process, `-j1`, 12G / 3600 s)

```console
$ bash .bench/xcii34/run_chunk.sh x593optnegsm2 x86 3600 X593_t_000
=== COMPILE X593_t_000 ...
=== COMPILE MAIN ...
=== LINK ...
=== RUN x593optnegsm2 ... timeout=3600s ===
=== DONE x593optnegsm2 rc=0 ...
```

Decisive lines from `.bench/xcii34/work/x593optnegsm2.out`:

```text
X58_TASK_START x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 1797182288.994458
X58_TASK x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0
X58_NFREES x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0
X58_REGISTRY x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 3
X58_AXIOMS x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 3
X58_TASK_END x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 1797182289.566834
```

Task-local wall `0.572376 s`. Cap line:

```text
cap.sh: group=349927 rc=0 sampled_group_peak_rss_kb=307112 max_process_vmhwm_kb=307112
```

## Acceptance

`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`, `REGISTRY 3`, `AXIOMS 3` — the dependency-closed
half of this development-exposed admission. This row is recorded in
`research/receipts/xcii25-dependency-closed-replay.json` (the `xcii593_extension`).
