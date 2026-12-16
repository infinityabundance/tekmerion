# XCII.680 — kernel check of the three reserve2 emitted answers (T11.109.1 follow-up)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Prior receipt:** `research/receipts/xcii679-reserve2-run.md` (unchanged historical record; it reports 3/3 `proved at emitter`, which means the jailed emitter emitted an answer and explicitly records that no kernel check was run).
- **Scope:** This receipt records the orchestrator's subsequent sealed kernel checks of the three reserve2 answers. No new emission, no target modification, no coverage change, no human-proof read.

## 1. Answers checked (from the XCII.679 jailed run)

| task | answer path | answer sha256 | bytes |
|---|---|---|---:|
| `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | `.bench/xcii678/bench/00-x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT/answer.txt` | `e523e1890a4cab165232e0e8644cd88d279e6e84b1c57ddfa9011a22f7a0e319` | 2055 |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | `.bench/xcii678/bench/01-x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT/answer.txt` | `53f27d15eb1c0cf2539b6f8cbc07730e1884b341e1875be3fb8d740b93eaf53e` | 4315 |
| `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | `.bench/xcii678/bench/02-x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT/answer.txt` | `00a450ff46c7ebe2183bb0eafbd880bc6b2d91b0bf8d4aa0b4305e80e9703545` | 4319 |

These match the `answer_sha256` column in `research/sealed/reserve2/sealed-results.csv`.

## 2. Kernel check command pattern

Each target was checked sequentially (one HOL process at a time) under the explicit 6G cap with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/verify_sessions.jsonl`:

```
tools/cap.sh --timeout 900 6G -- tools/sealed_capture.sh \
  --task <task> --arch x86 \
  --statement /mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/queries/<task>.txt \
  --library-dir .bench/xcii34/gen \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/<object> \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii678/bench/<dir>/answer.txt \
  --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/harness-manifest.json \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii678/verify_<dir>
```

(The first attempt without `--sealed-manifest research/sealed/reserve2/harness-manifest.json` was refused by `sealed-binding` because the targets are not in the global population2 manifest; rc=4 before any kernel run. The reserve2 manifest was used for the actual checks.)

## 3. Results — all three leave a residual (no kernel verdict)

| task | wrapper rc | transcript | decisive lines |
|---|---:|---|---|
| `x86.bignum_deamont_p256_alt...` | 5 | `.bench/xcii678/verify_00-.../verdict.transcript` | `===RESIDUAL===` (original goal, 1 subgoal); `ANSWER_EXCEPTION: Failure("DISCH_TAC")`; `===TACTIC EXCEPTION===`; `sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)` |
| `x86.bignum_deamont_p384...` | 5 | `.bench/xcii678/verify_01-.../verdict.transcript` | same: `===RESIDUAL===`, `Failure("DISCH_TAC")`, `===TACTIC EXCEPTION===`, adjudicator rc=1, kernel rc=0 |
| `x86.bignum_deamont_p384_alt...` | 5 | `.bench/xcii678/verify_02-.../verdict.transcript` | same: `===RESIDUAL===`, `Failure("DISCH_TAC")`, `===TACTIC EXCEPTION===`, adjudicator rc=1, kernel rc=0 |

No `===VERDICT===` or `===CLOSED===` was produced. `cap.sh` observed `elapsed_s` 57.112, 60.125 and 61.217; no cap fired. The residual goal is the original theorem in each case (the tactic exception reverts the goal stack).

## 4. Meaning and limits

- XCII.679's `proved` meant **emitted by the frozen emitter inside the jail**. This receipt shows none of the three emitted answers closes in the kernel; the named residual is `Failure("DISCH_TAC")` for all three (likely the deamont code shape differs from the demont constructor's assumed statement/step form).
- Therefore these 3 reserve targets add **0 coverage rows** and are **not proofs**. They are spent and development-exposed; no synthesis/blind/coverage claim is made.
- This is a useful result for the review's point: static query-shape scope correctly predicted emitter attemptability (3/3 emitted) but not kernel closure; the next constructor improvement is the deamont `DISCH_TAC` residual (tracked as T11.109.9), not another blind spend.
- No human proof content was read; the reserve2 manifest identity hashes were computed by the sanctioned selector/tool by hash-only streaming (as recorded in XCII.678/679).

<!-- TEKMERION_HARNESS_SESSIONS -->
verify_ledger kernel_sessions=4 elapsed_s=179.147 max_session_s=61.217 nonzero_rc=4
<!-- END TEKMERION_HARNESS_SESSIONS -->
