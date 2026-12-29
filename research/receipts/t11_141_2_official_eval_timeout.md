# T11.141.2 — Official evaluator TIMEOUT on the re-timed `cmul_p521_alt` answer

- **Date (Coordinated Universal Time, UTC):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch and base commit:** `staging`, base commit `3838fa4e53786de6e39c8d0ac45ddbe48e73e97c`
- **Scope:** record the orchestrator's decision-0043 isolated official-evaluator outcome for the re-timed `x86.bignum_cmul_p521_alt` answer. This subagent did **not** run the official evaluator and did not re-run it. No admission, no coverage change, no sealed-target or proof-tree access, no git commit or push.
- **Write set:** this receipt, `research/receipts/t11_141_2_official_eval_timeout_measurements/` (tiny evidence copies), and the T11.141.2 validation receipt/measurements described in `research/receipts/t11_141_2_validation.md`. Existing `research/receipts/t11_141_2_retime_refreeze.md` is kept intact.
- **Measurements:** `research/receipts/t11_141_2_official_eval_timeout_measurements/` (largest file 1,735 bytes; every blob well below 8,388,608 bytes).

**Abbreviations:** TIMEOUT means the external judge's time-budget verdict; SHA-256 means Secure Hash Algorithm 256-bit; UTC means Coordinated Universal Time; RC means return code; KiB means kibibyte; GiB means gibibyte; s means seconds; B means bytes; `p521_alt` denotes `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`.

## 1. Actual outcome

The orchestrator ran the decision-0043 isolated official evaluator on the T11.141.2 answer for `x86.bignum_cmul_p521_alt` in eval directory `.bench/s2n-bignum-bench/eval-20261229_223850` (eval start 2026-12-29 22:38:54 UTC; judge written 22:42:48 UTC). The result is a **timeout, not an admission**:

| Item | Value |
|---|---|
| Judge file | `.bench/s2n-bignum-bench/eval-20261229_223850/x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT.judge.txt` |
| Judge content | `TIMEOUT` (7 bytes, no trailing newline; SHA-256 `ab5b50c3846ccfef52997e6e153b187022cde34b543019aa4feaf1f732feff50`) |
| Verbatim PROFILE line | `PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.026 TIMEOUT` |
| Run wrapper RC | `0` (wrapper succeeded; the judge verdict is TIMEOUT) |
| Run cap line | `cap.sh: group=606838 rc=0 sampled_group_peak_rss_kb=1206400 max_process_vmhwm_kb=1063640 elapsed_s=226.791` |
| Run cap preflight | `cap.sh: preflight memory available_gb=56 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0` |
| Combine wrapper RC | `0`; cap line `cap.sh: group=606213 rc=0 sampled_group_peak_rss_kb=320612 max_process_vmhwm_kb=180888 elapsed_s=4.111` |
| Combine stdout | `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT: syntactic check PASSED` (eval dir `eval-20261229_223850`) |
| Answer path | `.bench/t11_141_2_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT/work/x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT/answer.txt` |
| Answer size | 587,269 bytes |
| Answer SHA-256 | `e130318ad14c7c3adfc2e6ad75593d6ec76f85d2ad82baf86aca472495931953` |
| Answer vs preserved tactic | byte-identical to `research/receipts/t11_141_2_retime_refreeze_measurements/cmul_p521_alt_emitted.tactic` (same SHA-256 and size) |
| Run stdout excerpt | compiled and started `.bench/s2n-bignum-bench/eval-20261229_223850/ml_files_x86_bignum_cmul_p521_alt.ml` (`Compiling`, `Running`) |
| Run output tail | `ANSWER_EXCEPTION: Ml_files_x86_bignum_cmul_p521_alt.S2n_bignum_bench_timeout` then `PROFILE ... 150.026 TIMEOUT` |
| Full run outlog | 202,191 bytes, SHA-256 `5ab368ff476f9ebcaacdbd0cd1802ed3a07a1e4c268d6e282b5efebbb6d2b6a7` (not copied whole; head/tail excerpt in `outlog_excerpt.txt`) |

The wrapper elapsed (`226.791 s`) includes HOL Light startup and the 150 s judged run; the evaluator's own judge budget fired at 150.026 s with `S2n_bignum_bench_timeout`. A timeout produces no admission-eligible verdict receipt, so no schema receipt is claimed and the answer was not applied.

## 2. Commands used

The official evaluator is orchestrator-only under decision 0043 and was **not** re-run by this subagent. The exact orchestrator command lines were not captured in a transcript available to this subagent; the recorded decision-0043 command shape from `research/receipts/t11_139_admission_official_eval_and_apply.md` §1 is:

```
bwrap --unshare-net --dev-bind / / \
  --ro-bind /mnt/1tb_kingston/Tekmerion /mnt/1tb_kingston/Tekmerion \
  --bind /mnt/1tb_kingston/Tekmerion/.bench /mnt/1tb_kingston/Tekmerion/.bench \
  -- /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 3000 16G -- \
     /usr/bin/python3 combine-answer-and-setup.py <workdir> 1
; bwrap --unshare-net --dev-bind / / \
  --ro-bind /mnt/1tb_kingston/Tekmerion /mnt/1tb_kingston/Tekmerion \
  --bind /mnt/1tb_kingston/Tekmerion/.bench /mnt/1tb_kingston/Tekmerion/.bench \
  -- /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 3000 16G -- \
     bash run-answers.sh <eval_dir> 1
```

with `<workdir>` = `.bench/t11_141_2_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT` and `<eval_dir>` = `.bench/s2n-bignum-bench/eval-20261229_223850`. The evidence files this subagent copied and hashed use ordinary `cp`, `cat`, `od`, `stat`, `sha256sum`, `wc`, `head`, `tail` and `free -g`; the exact copy targets and digests are listed in `research/receipts/t11_141_2_official_eval_timeout_measurements/sha256s.txt` and `metadata.txt`, and `free -g` before validation is in `free_g_validation.txt` (Mem available 56 GiB). No Python was run by this subagent.

## 3. Interpretation

- The unchanged official-evaluator budget is 150 s (`PROFILE ... 150.000 TIMEOUT` in `research/receipts/t11_140_publication_validation_measurements/p521_alt_official_eval_timeout/profile_excerpt.txt`; this run judged at 150.026 s).
- The T11.141.2 capture measurement for this same answer was 507.222 s inner and 529.276 s outer (`research/receipts/t11_141_2_retime_refreeze.md` §5.2), down from the T11.140.4 baseline 757.496 s inner / 776.593 s outer (-33.0% / -31.8%). The zero-skipping change therefore reduced the measured work substantially, but the answer is still far above the unchanged 150 s budget and the judge timed out as predicted by the capture comparison.
- No admission, no coverage row, and no capability claim resulted. The development corpus/regression corpus/coverage counters are unchanged by this run; the answer remains a development candidate only.
- The answer itself still closes in the capture (`===CLOSED===`); this timeout is a performance-budget failure, not a correctness failure, and no proof-authority issue is recorded.

## 4. Next performance target

To clear the unchanged 150 s judge, the `p521_alt` tactic must run at least ~3.4× faster than the measured 507 s capture (and recall the judged run reached only state `s79` before the 150 s timeout). The next target is to identify and reduce the dominant cost in the generated `p521_alt` answer/tactic without changing the judged budget or specification:

- first, obtain per-phase or per-rule timing for the `p521_alt` answer (the T11.140.4 diagnostic baseline recorded 679.296 s tactic CPU, so the remaining cost is inside the emitted proof text / HOL kernel replay, not only the OCaml capture wrapper);
- then reduce the emitted proof work (largest inference blocks or repeated linear/carry-certificate steps in the p521_alt tactic) and re-measure under the unchanged 4 GiB / 900 s capture driver before any further official-evaluator attempt;
- do not re-run the official evaluator until a capture result is credibly close to or below 150 s, since each run consumes the 16 GiB cap and yields only a TIMEOUT.

## 5. Evidence files

All under `research/receipts/t11_141_2_official_eval_timeout_measurements/`:

- `judge.txt` — content `TIMEOUT`, SHA-256 `ab5b50c3846ccfef52997e6e153b187022cde34b543019aa4feaf1f732feff50` (7 bytes).
- `combine_bwrap.stdout`, `combine_bwrap.stderr`, `run_bwrap.stdout`, `run_bwrap.stderr` — unchanged copies of the orchestrator wrapper streams.
- `compile.log` — evaluator compile log (`* HOL-Light syntax in effect *`, 36 bytes).
- `log_eval-20261229_223850.txt` — evaluator portfolio log (137 bytes).
- `outlog_excerpt.txt` — head/tail truncated excerpt of the 202,191-byte run outlog (full outlog SHA-256 and size in `sha256s.txt`).
- `sha256s.txt`, `metadata.txt`, `free_g_validation.txt` — digests/sizes/paths, run metadata and cap lines, and `free -g`.

Final receipt lint: see `research/receipts/t11_141_2_validation.md` (`target/debug/receipt_lint research/receipts`).
