# XCII.594 — dependency-closed replay: `arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT`

- Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `7597895` (not switched; no commit, no push).
- Exposure: **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`); this is not a sealed evaluation.
- Answer: `.bench/xcii594/workdirs/arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT/answer.fed` (verbatim; the generator digest-gates it before substitution).
- Generator: `.bench/xcii594/gen_x594.py`; module `X594_t_002`; local copy of the unmodified XCII.34 harness logic (`.bench/xcii594/run_chunk.sh`, writes confined to `.bench/xcii594/**`).
- **Permitted sources only.** The machine code is built from the object with `define_from_elf` (+ `define_trimmed` and `ARM_MK_EXEC_RULE` for x86), exactly as `tools/sealed_capture.sh` builds the sealed unit; the goal statement is the benchmark query; the missing moduli are the receipted definitions from `tools/x25_moduli_extra.ml` (derived from the `.S` constant loads). **No upstream proof file is opened**, and the benchmark's cheated `ml_files` corpus is never loaded.
- The applied tactic is inserted verbatim as the binding `x594_tac`; no proof text is copied into it.

## Run (one process, `-j1`, 12G / 3600 s)

```console
$ bash .bench/xcii594/run_chunk.sh x594nsm24 arm 3600 X594_t_002
=== COMPILE X594_t_002 ...
=== COMPILE MAIN ...
=== LINK ...
=== RUN x594nsm24 ... timeout=3600s ===
=== DONE x594nsm24 rc=0 ...
```

Decisive lines from `.bench/xcii594/replay-work/x594nsm24.out`:

```text
X58_TASK_START arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT 1797183466.666466
X58_TASK arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT 0
X58_NFREES arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT 0
X58_REGISTRY arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT 3
X58_AXIOMS arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT 3
X58_TASK_END arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT 1797183467.120462
```

Task-local wall `0.453996 s`. Cap line:

```text
cap.sh: group=383758 rc=0 sampled_group_peak_rss_kb=175308 max_process_vmhwm_kb=175372
```

## Acceptance

`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`, `REGISTRY 3`, `AXIOMS 3` — the
dependency-closed half of this development-exposed admission.  This row is
recorded in `research/receipts/xcii25-dependency-closed-replay.json`
(the `xcii594_extension`).
