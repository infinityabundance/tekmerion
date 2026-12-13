# XCII.592 — dependency-closed replay: `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT`

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `d4e7e34` (not switched; no commit, no push).
- Exposure: **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`); this is not a sealed evaluation.
- Answer: `.bench/xcii591/workdirs/arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT/answer.fed` (verbatim; the generator digest-gates it before substitution).
- Generator: `.bench/xcii592/gen_x592.py` (adaptation of XCII.584's `gen_x584.py`); module `X592_t_002`; the shared, unmodified XCII.34 harness `run_chunk.sh`.
- Upstream defining file (read mechanically only): `.bench/s2n-bignum/arm/proofs/bignum_optneg_sm2.ml`; the located `_CORRECT` statement equals the benchmark `problems.json` query modulo whitespace. The applied tactic is inserted verbatim as the binding `x592_tac`; no proof text is copied into the tactic. The cheated `ml_files` corpus is never loaded.

## Run (one process, `-j1`, 12G / 3600 s)

```console
$ bash .bench/xcii34/run_chunk.sh x592optnegsm2 arm 3600 X592_t_002
=== COMPILE X592_t_002 ...
=== COMPILE MAIN ...
=== LINK ...
=== RUN x592optnegsm2 ... timeout=3600s ===
=== DONE x592optnegsm2 rc=0 ...
```

Decisive lines from `.bench/xcii34/work/x592optnegsm2.out`:

```text
X58_TASK_START arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 1797181427.278852
X58_TASK arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0
X58_NFREES arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0
X58_REGISTRY arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 3
X58_AXIOMS arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 3
X58_TASK_END arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 1797181427.662881
```

Task-local wall `0.384029 s`. Cap line:

```text
cap.sh: group=315458 rc=0 sampled_group_peak_rss_kb=174912 max_process_vmhwm_kb=174912
```

## Acceptance

`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`, `REGISTRY 3`, `AXIOMS 3` — the dependency-closed
half of this development-exposed admission. This row is recorded in
`research/receipts/xcii25-dependency-closed-replay.json` (the `xcii592_extension`).
