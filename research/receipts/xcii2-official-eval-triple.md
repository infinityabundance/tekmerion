# XCII.2 — official evaluator run: ARM tripling p256, p384 (2/898 → 50/898)

- **Date:** 2026-12-01
- **Authority:** the s2n-bignum-bench Pass@1 static pipeline
  (`retrieve-problem.py` → `combine-answer-and-setup.py` → `run-answers.sh` →
  `collect-verdicts.py`), unmodified, run against the answers that
  `target/debug/emit --mode answer` produces.
- **Answers:** the inlined `BRIDGE_TRIPLE_REF_TAC` answers from commit `2d8115b`
  (`tools/bridge_triple_ref.ml`). See `research/receipts/telos032-triple-close.md`
  for the mechanism and the local `make`/`STATEMENT_OK` proofs.

## Verdict (decisive run `eval-20261201_174009`, official 120 s per-problem timeout)

`results-official.csv`:

```
Problem,Verdict
arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT,OK
arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT,OK
--,
SUMMARY,
OK,2
```

Judge files (each exactly the two bytes `OK`), and the `bench_run` PROFILE lines:

```
eval-20261201_174009/arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT.judge.txt: OK
eval-20261201_174009/arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT.judge.txt: OK
PROFILE arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT 41.059 OK
PROFILE arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT 104.553 OK
```

Both prove inside the tracked 120 s per-problem budget. A second run
(`eval-20261201_173534`, 900 s safety timeout) gave the same result
(`PROFILE … 41.025 OK`, `… 104.199 OK`, `OK,2`). No `ANSWER_EXCEPTION`,
`Failure`, `TIMEOUT`, or `CHEATING` in either run; `run.errlog` empty.

## Conditions (recorded)

- `num_cores = 1` (one proof build at a time); `tools/cap.sh … 12G` never fired
  (`sampled_group_peak_rss_kb = 985200` ≈ 0.94 GB).
- Only these two task ids were placed in the workdir; `problems.json`,
  `timeouts.json`, `run-answers.sh`, `collect-verdicts.py`, `synchk.sh` are the
  shipped files. The tracked `timeout-map.json` (120 s on these tasks) was not
  edited; the combine/enforce step used a local copy with those ids at 900 s
  (run #1) and at the exact official 120 s (run #2, decisive).

## Effect on coverage

The prior frozen run `xcii1-official-eval-48.csv` recorded 48/898. This run adds
two official `OK` tasks. The canonical ledger (`research/axis-a/coverage.csv`,
`coverage-summary.json`, `coverage-by-op.csv`) now records **50/898**, derived
from the **union** of `xcii1-official-eval-48.csv` (48) and this file (2). The 48
receipt is preserved unchanged; the delta is this file.

Remaining ARM tripling: p256k1 and sm2 (held-out guard), p521 (sparse modulus).
x86 tripling: not yet wired. See `telos032-triple-close.md` §5.
