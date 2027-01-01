# T11.151.2 official evaluator run for ARM `tomont_p256`: timeout (no verdict, not admitted)

Date: 2027-01-01. Task: `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`.
Repository publication is handled by the orchestrator.

## 1. Preconditions

- Kernel closure of the emitted tactic in the development capture is recorded in
  `t11_151_2_arm_tomont_stepwise_closure.md`: `===CLOSED===`,
  `EMITTED_SUBGOALS=0`, `"subgoals":0`, emitted tactic 1,026,505 bytes SHA-256
  `338e48b765db3b966648c5521a1d77875714b53b77cfbaa1130172fdc0fcfef7`.
- A debug-disabled re-capture measured the same closure at
  `cap.sh: group=2353 rc=0 ... elapsed_s=711.656` (inner) / `743.173` (outer).
- Frozen manifest: `6c8111f1f09da5b1734af4a1f2b148c7ebc8b11e4e814afa19ecb3f74f0db4ff`
  (`freeze_sealed_engine --verify` = ok).
- The answer staged for evaluation is the emitted tactic (1,026,505 bytes, same
  SHA-256) at
  `.bench/t11_151_2_official_eval/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/work/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT/answer.txt`.
- Decision 0043 isolated official evaluator procedure (`bwrap --unshare-net`,
  read-only repository mount, writable git-ignored `.bench`, 4G cap).

## 2. Isolated evaluator commands and outputs

`free -g` before stage 1: available 64 GiB (4G cap compliant under 3×).

Stage 1 (combine):

```text
cap.sh: preflight memory available_gb=64 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT: syntactic check PASSED
eval-20270101_120226
cap.sh: group=3290216 rc=0 sampled_group_peak_rss_kb=369436 max_process_vm_hwm_kb=220784 elapsed_s=5.161
```

Stage 2 (run answers, linear 1):

```text
cap.sh: preflight memory available_gb=63 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20270101_120226/ml_files_arm_bignum_tomont_p256.ml: Compiling
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20270101_120226/ml_files_arm_bignum_tomont_p256.ml: Running
    * HOL-Light syntax in effect *
cap.sh: group=3290451 rc=0 sampled_group_peak_rss_kb=1536476 max_process_vmhwm_kb=1375924 elapsed_s=217.985
```

## 3. Verdict

- `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.judge.txt` is **empty**
  (0 bytes, SHA-256
  `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`); no
  `OK` verdict was produced. The captured evaluator run log ends without
  `===CLOSED===` and without a judge verdict.
- The per-problem timeout recorded in
  `.bench/s2n-bignum-bench/timeout-map.json` for this task is
  `timeout_sec = 120` (`prove_secs = 6.926` from the reference); the answer
  tactic needs ~704-712 s in the development caps, so the isolated evaluator
  terminated the problem at its 120 s limit and produced no verdict.
- Consequence: the row is **not admitted**; coverage remains **292/898**
  (strict 259 + 33). No admission transaction was run.
- This does not retract the kernel closure: the emitted tactic is kernel-closed
  in the development capture, and the blocker for admission is evaluator
  budget/performance (a ~6x reduction from ~705 s to below 120 s), not proof
  correctness.

## 4. Evidence

Under `research/receipts/t11_151_2_official_eval_evidence/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/`:

| file | sha256 |
|---|---|
| `judge.txt` (empty) | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `run.outlog` | `a7331f0b78af26e5214004be98c80233d5152efc3c63d17270f8cc32d2fb5a2c` |
| `combine_bwrap.stdout` | `537ddba10252b9e44b8d412d769789122f5315afbd4765437e201d08fd543d18` |
| `combine_bwrap.stderr` | `d7b2d21d2d42ac8f6a32c8d85eedc2640a61de6c2f18eae5079326a89d2d3fb7` |
| `run_bwrap.stdout` | `8917ab5b95032c27e4e3138d60bb6844963fabbc39626f23b7027d51f1500f1f` |
| `run_bwrap.stderr` | `b96c1c58e9db5b499815aec78029c6f0e967bf4199b877c1f7cadc5c5c6bbb82` |

Evaluator directory: `.bench/s2n-bignum-bench/eval-20270101_120226`.

## 5. Next step

Reduce the ARM `tomont_p256` tactic construction/check time (currently ~705 s
in development caps) below the 120 s evaluator budget, then re-run the
decision-0043 isolated evaluator and, only on `OK`, run the sanctioned
admission path. This is a performance target for the step-wise construction
(e.g. avoiding repeated proof construction/certification work per step and
reusing certified facts), not a soundness gap. The verified official result
must not be claimed until an `OK` judge exists.
