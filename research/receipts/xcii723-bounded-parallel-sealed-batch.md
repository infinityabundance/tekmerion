# XCII.723 — Bounded parallel obligations and batch endpoint inside sealed isolation

T11.116.4.  This receipt records the bounded worker pool and deterministic
batch endpoint added to the sealed-clean fork server, the rebuilt/re-pinned
sealed-clean images for arm and x86, the measured serial-vs-parallel
decode/warm-child demonstration and the two-obligation real batch demo, the
live isolation/adversarial test results, and the honest limits and scope.  No
file under `src/`, no kernel/prelude/definition byte, no coverage row, no
reserve population and no development preloaded image was changed or used.  No
human proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines).

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `b680cb17`
- Decision: `research/decisions/0012-bounded-parallel-sealed-batch.md`
  (amends the server/image pins of decision 0011; kernel replay and trust
  fence unchanged)
- supersedes: []
- superseded_by: null
- Task: T11.116.4 (P0), under decision 0010 (`16G` heavy cap)

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=b680cb1788ab72ce23252a548f8ad595d485f27f branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

The sealed-clean warm fork server now accepts a fail-closed batch request
(`batch=1`, `job_count`, `job.<idx>.*`) and runs at most an explicitly bounded
number of fresh copy-on-write children concurrently, each with its own 0700
scratch directory and its own hard `RLIMIT_AS` lowered by a deterministic C stub
to the per-worker budget, never `setsid`, with responses emitted in submission
order; the worker pool is computed from an explicit 16G aggregate budget, 4G
per-worker memory and `free -g` plus the AGENTS §7a 3x safety rule (4 workers on
this 69–72G-available host), and the server enforces
`min(requested, budget/per_worker, hard_max=64)`.  Measured decode/warm-child
demo: serial 1.723928 s vs parallel 0.449264 s (3.837x) with identical
deterministic digest `2aa32e72…` across serial, parallel1 and parallel2 and a
second-batch repeat; max_active=4, interval overlap=4, 23/23 live checks
passed.  Two real `arm.bignum_add` obligations ran concurrently in one batch
(batch wall 2.709335 s, child walls 2.666041/2.652739 s, both kernel rc=0 and
adjudicator rc=0, deterministic digest `264bd517…`), parent init 31.230825 s;
existing single-fork selftest 25/25 passed on the rebuilt image.  All runs were
capped (`16G`); no development `Mont_help`/preloaded image was loaded.

## 2. Resource record

Host memory and guard at the end of the runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          53          22           0          48          71
Swap:            125           4         121
$ sh tools/mem_guard.sh build
mem_guard: available_gb=71 full_avg10=0.00 class=build class_cap_gb=16 recommended_gb=23 chosen_gb=16 verdict=allow reason=ok
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

Worker-plan inputs in the live selftest run: `available_gb=72`,
`memory_budget_gb=16`, `per_worker_gb=4`, `heavy_cap_gb=16`,
`budget_workers=4`, `memory_safe_workers=6`, `max_workers=4`.  The final capped
session ledger covers image builds, unit tests, both selftests, the real
obligation batch and nested compile/link cap invocations:

```text
$ python3 tools/session_budget.py --ledger .bench/t1111164/sessions.jsonl
kernel_sessions=119 elapsed_s=303.969 max_session_s=94.023 nonzero_rc=1
```

`nonzero_rc=1` is the first parallel-selftest attempt, which failed only because
the new `isolation_rlimit_as_bytes` parser initially read the word `address`
instead of the numeric limit; the server parser was fixed (`set_rlimit` itself
had already blocked the 4.5 GiB allocation), the images were rebuilt and both
selftests reran `rc=0`.  All heavy commands ran under `tools/cap.sh` with cap
`16G`; no cap fired.  Key outer cap lines (actual stderr):

```text
build det double:        cap.sh: group=936219 rc=0 sampled_group_peak_rss_kb=110224 max_process_vmhwm_kb=39168 elapsed_s=3.688
parallel selftest final: cap.sh: group=938154 rc=0 sampled_group_peak_rss_kb=1097280 max_process_vmhwm_kb=234196 elapsed_s=34.957
fork selftest:           cap.sh: group=924685 rc=0 sampled_group_peak_rss_kb=478616 max_process_vmhwm_kb=208240 elapsed_s=94.023
real obligation batch:   cap.sh: group=934064 rc=0 sampled_group_peak_rss_kb=683708 max_process_vmhwm_kb=241092 elapsed_s=39.044
unit tests:              cap.sh: group=933954 rc=0 sampled_group_peak_rss_kb=48816 max_process_vmhwm_kb=28632 elapsed_s=0.709
```

## 3. Files added/changed (implementation commit `b680cb17`)

Digests are `sha256sum` outputs on the committed working tree:

| path | role | sha256 |
|---|---|---|
| `tools/sealed_clean_fork_server.ml` | bounded worker pool, batch protocol, per-child rlimit, deterministic order | `6b1d400cae911494a41acfbb981eadbdcd1b94c0112b18fb974b068df3594e02` |
| `tools/sealed_clean_capture.py` | worker plan/preflight, batch client, batch reply parsing, `--build-only` plan | `1a088dc7c5a95f25ab86842887f511b87dce4d3990532c4d004c39977cf4080e` |
| `tools/sealed_clean_image.py` | deterministic generated `sealed_clean_rlimit.c` in image manifest | `ddef092af91e64522f1158b9b748f1e6aad57fcbb8a1e3b793b7774f91c97742` |
| `tools/build_sealed_clean_image.sh` | compile/link the rlimit stub under cap | `32b6b471c05f10278e8ff76001fc8fb6ee5def2f97d6b53ae3d3d591e06e5188` |
| `tools/sealed_clean_batch.py` | bounded batch CLI/API with deterministic manifest/digest | `df16c87987c78b673871a23a070a47f1b3499fed3c888b03d2a3b1fdc2dc10d6` |
| `tools/sealed_clean_parallel_selftest.py` | live parallel/isolation/adversarial selftest + demo | `4bb53487ebf8bbfbd296466b04ad03271b1ffa5232008e63c07e93f4e3a6565d` |
| `tests/test_sealed_clean_batch.py` | 6 deterministic unit tests (no HOL run) | `05fd92385beb5cc71d612b6c15da7d12b061afbebaa9b08456ef49b246a387c5` |
| `research/sealed/sealed-clean/README.md` | batch/worker-limit usage and limits | `b2ca08ac8feeaf71dd12f1bb5e944178191241c624b8c02889b65356a57b403c` |
| `research/decisions/0012-bounded-parallel-sealed-batch.md` | decision record | `8bc14b96b87b1f745e8d40024eced87fc81af731f8a7ee02c861b1e2d4506a4d` |
| `research/sealed/sealed-clean/manifest.arm.json` | re-frozen ARM image manifest | `6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e` |
| `research/sealed/sealed-clean/manifest.x86.json` | re-frozen x86 image manifest | `e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e` |
| `research/sealed/sealed-clean/meta.arm.ml` | regenerated ARM pin module | `93357596d377e8bd7eadef12fe7a0135aa92b94d456a634d7f554642fc4152d7` |
| `research/sealed/sealed-clean/meta.x86.ml` | regenerated x86 pin module | `638fd71d913e44b568fbba27ebcccf568e9ae48f3d6f2f6fb27f7ee88c52cb17` |

No `src/**` file changed:

```text
$ git --no-pager diff --name-only b680cb17^ b680cb17 -- src | wc -l
0
```

No allowlist module was added and no `Mont_help`/`Dev_moduli` module or
marshaled theorem value entered the image.  The added C stub only lowers the
child's `RLIMIT_AS`; it is not trusted kernel code and contains no theorem data.

## 4. Rebuilt sealed-clean image, pins and deterministic double build

The frozen allowlisted modules are unchanged (`Hol_lib`, `Hol_loader`,
`Bignum`, `X25_prelude_<arch>`, `X25_defs`, definition-only
`X25_bignum_defs`); the image file set now has 17 entries including
`src/sealed_clean_rlimit.c` and `manifest.json`.  New pre-evaluation pins:

```text
arm: freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e files=16 external=27 server_sha256=f713a911282019b375c6506939793665c7e22fa5dd1196ba7c2e3b650caa721f
x86: freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e files=16 external=27 server_sha256=8587d994e05cad1b171a16e2ec2e52ed19dcafef30c7f27b500f6d51d1415728
```

Two independent builds of each architecture (`det1`, `det2`) were run
sequentially under the 16G cap; actual comparison lines:

```text
--- arm ---
MANIFEST_IDENTICAL_arm
META_IDENTICAL_arm
MANIFEST_MATCHES_COMMITTED_arm
META_MATCHES_COMMITTED_arm
f713a911282019b375c6506939793665c7e22fa5dd1196ba7c2e3b650caa721f  .bench/t1111164/det1/arm/bin/sealed_clean_server.exe
f713a911282019b375c6506939793665c7e22fa5dd1196ba7c2e3b650caa721f  .bench/t1111164/det2/arm/bin/sealed_clean_server.exe
f713a911282019b375c6506939793665c7e22fa5dd1196ba7c2e3b650caa721f  .bench/sealed-clean/arm/bin/sealed_clean_server.exe
--- x86 ---
MANIFEST_IDENTICAL_x86
META_IDENTICAL_x86
MANIFEST_MATCHES_COMMITTED_x86
META_MATCHES_COMMITTED_x86
8587d994e05cad1b171a16e2ec2e52ed19dcafef30c7f27b500f6d51d1415728  .bench/t1111164/det1/x86/bin/sealed_clean_server.exe
8587d994e05cad1b171a16e2ec2e52ed19dcafef30c7f27b500f6d51d1415728  .bench/t1111164/det2/x86/bin/sealed_clean_server.exe
8587d994e05cad1b171a16e2ec2e52ed19dcafef30c7f27b500f6d51d1415728  .bench/sealed-clean/x86/bin/sealed_clean_server.exe
```

Audit lines for the rebuilt images (actual):

```text
sealed_clean_image: audit OK arch=arm freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
sealed_clean_image: audit OK arch=x86 freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
```

## 5. Bounded parallel batch server and selftest results

The server validates every batch job before forking (wrong SHA, prohibited
plugin token, wrong arch, missing/duplicate keys, bad job count, duplicate id,
overlapping paths all refuse with no spawn).  `max_batch_jobs=128`,
`max_workers_hard_limit=64`; each child lowers soft+hard `RLIMIT_AS` to the
per-worker budget, closes inherited FDs, runs in its own fresh 0700 scratch
with distinct output/isolation paths, stays in the parent process group (no
`setsid`), and is purged on exit; the parent verifies HOL constants/axioms/
definitions counts and sentinel are unchanged.  Responses are always emitted in
submission order (`BATCH_BEGIN`, ordered `RESULT`, `BATCH_END`), with progress
lines in the server log.

Decode/warm-child demo selftest command (actual final run):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 900 16G -- \
    python3 tools/sealed_clean_parallel_selftest.py \
      --image-dir .bench/sealed-clean/arm/image \
      --workdir .bench/t1111164/parallel_selftest --cap 16G --timeout 300
SELFTEST_CHECK name=server_ready_bounded_worker_config ok=yes {"parent_init_wall_s": 30.628623, ... "max_workers": "4", "memory_budget_mb": "16384", "per_worker_memory_mb": "4096", ...}
SELFTEST_CHECK name=serial_reference_checked ok=yes {"serial_digest": "2aa32e72d4e97b48626a0b3adfd0e4acd9ae52ba9c2cc034e832b00fb79d15e3", "serial_wall_s": 1.723928, "sum_child_wall_s": 1.714271}
SELFTEST_CHECK name=parallel_batch_matches_serial_content_and_order ok=yes {"parallel_digest": "2aa32e72d4e97b48626a0b3adfd0e4acd9ae52ba9c2cc034e832b00fb79d15e3", "parallel_wall_s": 0.449264, "serial_wall_s": 1.723928, "speedup_serial_over_parallel": 3.837}
SELFTEST_CHECK name=parallel_batch_was_actually_concurrent_and_bounded ok=yes {"max_workers": 4, "max_active": 4, "interval_overlap": 4, "parallel_wall_s": 0.449264}
SELFTEST_CHECK name=parallel_results_parent_unchanged_and_scratch_purged ok=yes {"job_count": 8, ...}
SELFTEST_CHECK name=parallel_isolation_fds_group_rlimit_and_distinct_pids ok=yes {... "expected_rlimit_as_bytes": 4294967296, ... "rlimit": "4294967296" (all 8)}
SELFTEST_CHECK name=no_cross_worker_definition_sentinel_or_scratch_leak ok=yes {"clean": "PLUGIN_CLEAN present=false sentinel=0", "mutate": "PLUGIN_MUTATE present=true sentinel=12345", "scratch_probe": "PLUGIN_SCRATCH_PROBE empty=true files=", "scratch_write": "PLUGIN_SCRATCH_WRITE files=task_secret.txt"}
SELFTEST_CHECK name=parallel_batch_repeat_digest_identical ok=yes {"parallel1_digest": "2aa32e72d4e97b48626a0b3adfd0e4acd9ae52ba9c2cc034e832b00fb79d15e3", "parallel2_digest": "2aa32e72d4e97b48626a0b3adfd0e4acd9ae52ba9c2cc034e832b00fb79d15e3", "parallel2_wall_s": 0.456067}
SELFTEST_CHECK name=per_worker_memory_cap_enforced_in_child ok=yes {"alloc_target_bytes": 4831838208, "rlimit_as_bytes": "4294967296", "transcript": "PLUGIN_ALLOC_BLOCKED exn=Out of memory"}
SELFTEST_CHECK name=batch_refuses_wrong_sha_before_spawn ok=yes {"reason": "job-1:plugin-sha256-mismatch"}
SELFTEST_CHECK name=batch_refuses_prohibited_plugin_token ok=yes {"reason": "job-0:prohibited-plugin-token:Marshal.from_string"}
SELFTEST_CHECK name=batch_refuses_wrong_arch ok=yes {"reason": "job-0:arch-mismatch"}
SELFTEST_CHECK name=batch_refuses_duplicate_id ok=yes {"reason": "batch-duplicate-id:same"}
SELFTEST_CHECK name=batch_refuses_path_overlap ok=yes {"reason": "batch-path-overlap"}
SELFTEST_CHECK name=batch_refuses_bad_job_count ok=yes {"reply": "REFUSED reason=job-count-out-of-range"}
SELFTEST_CHECK name=batch_refuses_missing_job_index ok=yes {"reply": "REFUSED reason=job-1:missing-key:id"}
SELFTEST_CHECK name=parent_clean_after_adversarial_refusals ok=yes {"transcript": "PLUGIN_CLEAN present=false sentinel=0", ...}
SELFTEST_CHECK name=batch_cli_prebuilt_decode_manifest_ordered ok=yes {"manifest_digest": "387b7b38d7b703ac6df2f17aa0fb0bc75f53b532c6d44f9d0c87cf02218570d5", "rc": 0, ...}
SELFTEST_CHECK name=image_audit_clean_with_batch_server ok=yes {"stdout": "sealed_clean_image: audit OK ... SEALED_CLEAN_IMAGE_AUDIT_OK"}
SELFTEST_CHECK name=capture_driver_still_refuses_mont_help ok=yes {"rc": 3, "stderr_tail": ["sealed_clean_capture: refused: extra-module 'mont_help' is not in the sealed-clean allowlist ..."]}
SELFTEST_CHECK name=trust_guard_still_refuses_preloaded_mont_help_library ok=yes {"rc": 3, "stderr_tail": ["sealed: refused: preloaded-image helper library/module detected ..."]}
SELFTEST_CHECK name=proof_exposure_log_zero ok=yes {"lines": 0, "path": "/mnt/1tb_kingston/Tekmerion/research/axis-a/proof-consultations.jsonl"}
SELFTEST_CHECK name=warm_server_log_all_parent_unchanged ok=yes {"parent_lines": 28, "parent_unchanged_yes": 28, "progress_lines": 18}
sealed_clean_parallel_selftest: checks=23 failures=0 report=/mnt/1tb_kingston/Tekmerion/.bench/t1111164/parallel_selftest/report.json
SEALED_CLEAN_PARALLEL_SELFTEST_OK
```

Real two-obligation batch demo through the batch CLI (actual command/output):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 600 16G -- \
    python3 tools/sealed_clean_batch.py \
      --spec .bench/t1111164/obligation_batch_spec.json \
      --image-dir .bench/sealed-clean/arm/image \
      --workdir .bench/t1111164/obligation_batch \
      --batch-id arm-bignum-add-batch --workers 2 \
      --memory-budget-gb 16 --per-worker-memory-gb 4 --heavy-cap-gb 16 \
      --cap 16G --timeout 300
SEALED_CLEAN_BATCH_PROGRESS phase=submit batch_id=arm-bignum-add-batch jobs=2 max_workers=2 memory_budget_mb=16384 per_worker_memory_mb=4096
SEALED_CLEAN_BATCH_PROGRESS phase=result index=0 id=add-a status=checked rc=0 child_wall_s=2.666041
SEALED_CLEAN_BATCH_PROGRESS phase=result index=1 id=add-b status=checked rc=0 child_wall_s=2.652739
SEALED_CLEAN_BATCH_RESULT batch_id=arm-bignum-add-batch job_count=2 status=checked results_digest=264bd5172f9a0f02649af40ae6a3f5ba32fe30f6ce233330f2eabad14b6337f6 batch_wall_s=2.709335 manifest=/mnt/1tb_kingston/Tekmerion/.bench/t1111164/obligation_batch/batch-manifest.deterministic.json
cap.sh: group=934064 rc=0 sampled_group_peak_rss_kb=683708 max_process_vmhwm_kb=241092 elapsed_s=39.044
```

Manifest facts: `max_workers=2`, `memory_budget_mb=16384`,
`per_worker_memory_mb=4096`, `max_active=2`, `fork_ready_wall_s=31.230825`;
both ordered jobs (`add-a` index 0, `add-b` index 1) show kernel `rc=0`,
adjudicator `rc=0`, `parent_unchanged=yes`, `scratch_purged=yes`,
`isolation_rlimit_as_bytes=4294967296`, and identical normalized transcript
digest `008b4d9c35f086088aad227ef39731c9dd9d6bfdb33a110e5e3bdd2863536421`
(expected conclusion/existence digest
`9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36`).
The deterministic manifest is
`.bench/t1111164/obligation_batch/batch-manifest.deterministic.json`; the full
timing manifest is `batch-manifest.json`.

Single-request regression selftest on the rebuilt image:

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 900 16G -- \
    python3 tools/sealed_clean_fork_selftest.py \
      --image-dir .bench/sealed-clean/arm/image \
      --workdir .bench/t1111164/fork_selftest --cap 16G --timeout 300
sealed_clean_fork_selftest: checks=25 failures=0 report=/mnt/1tb_kingston/Tekmerion/.bench/t1111164/fork_selftest/report.json
SEALED_CLEAN_FORK_SELFTEST_OK
cap.sh: group=924685 rc=0 sampled_group_peak_rss_kb=478616 max_process_vmhwm_kb=208240 elapsed_s=94.023
```

Targeted deterministic unit tests (new batch tests + existing image tests):

```text
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 300 16G -- \
    python3 -m unittest tests.test_sealed_clean_batch tests.test_sealed_clean_image -v
Ran 13 tests in 0.661s
OK
cap.sh: group=933954 rc=0 sampled_group_peak_rss_kb=48816 max_process_vmhwm_kb=28632 elapsed_s=0.709
```

## 6. Proof access, lint, dashboard and marginal-cost checks

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
```

Pre-commit checks (actual; marginal-cost count refresh follows this receipt's
session footer in the follow-up refresh commit, as in XCII.721):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
$ python3 tools/marginal_cost.py --check
marginal_cost: drift in json output: research/axis-a/marginal-cost.json
marginal_cost: drift in md output: research/axis-a/marginal-cost.md
rc=1
```

The marginal-cost drift is the pre-existing XCII.722 receipt-footer count drift
plus this new footer; the follow-up refresh commit updates
`research/axis-a/marginal-cost.{json,md}` from committed `HEAD` (which then
includes this receipt) and re-runs `--check`.

Blob-size check over all files changed in `b680cb17` and the receipt commit
(max blob size 1,947,791 bytes < 8,388,608 bytes limit):

```text
$ { git diff --name-only b680cb17^ b680cb17; git diff --cached --name-only; } \
    | sort -u > /tmp/t1111164_paths.txt
$ git ls-files -s -- $(cat /tmp/t1111164_paths.txt) \
    | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done \
    | sort -rn | head -15
1947791 TODO.md
66696 research/dashboard.json
51526 research/sealed/sealed-clean/manifest.arm.json
51397 research/sealed/sealed-clean/manifest.x86.json
41161 research/DASHBOARD.md
40242 tools/sealed_clean_capture.py
34970 tools/sealed_clean_fork_server.ml
31895 tools/sealed_clean_parallel_selftest.py
26594 tools/sealed_clean_batch.py
22371 tools/sealed_clean_image.py
20322 research/receipts/xcii723-bounded-parallel-sealed-batch.md
10537 tests/test_sealed_clean_batch.py
8310 research/sealed/sealed-clean/README.md
5357 tools/build_sealed_clean_image.sh
5321 research/decisions/0012-bounded-parallel-sealed-batch.md
```

## 7. Honest limits and blockers

- **Demo scope.** The 8-job serial-vs-parallel deterministic suite uses
  sealed-clean decode/warm/mutate/scratch/alloc children (no full kernel
  obligations for that 8-job digest demo); the two-job real batch uses
  `arm.bignum_add` and both jobs are kernel-checked and independently
  adjudicated.  No coverage, admission, reserve, synthesis, soundness or
  generalisation claim is made, and no protected/held-out target was touched.
- **Parent init still paid once.** The warm parent initialization is
  ~30.6–31.2 s on arm per server session; parallelism amortizes child work
  (measured 2.7 s batch wall for two 2.65 s children; 0.45 s vs 1.72 s for the
  8-job decode suite), not parent initialization.  No x86 batch timing was
  measured in this task; x86 image build/audit/double-build identity was
  verified.
- **Aggregate memory is bounded by per-worker `RLIMIT_AS` + worker count, not
  cgroups.** Each batch child lowers its own soft and hard `RLIMIT_AS`
  (verified 4294967296 bytes and a blocked 4.5 GiB allocation); the parent
  keeps the outer `tools/cap.sh` 16G cap and `cap.sh` preflight enforces the
  3x-cap rule.  AGENTS §7a's cgroup unavailability/aggregate caveat still
  applies; the default 4 workers x 4G = 16G nominal worker budget plus the
  parent process stays under the outer heavy cap on this host.
- **Dynamic plugins remain candidate answer code.** Native `Dynlink` still runs
  only inside per-job forked children; the parent never loads a plugin, child
  SHA/prohibited tokens are re-verified, and the real kernel/adjudicator decide
  verdicts.  No new trusted-base theorem value, axiom or kernel/prelude change
  was introduced.
- **Binary/image artefacts not committed.** Built server binaries and `.bench`
  outputs remain git-ignored per AGENTS §7; committed manifests/metas contain
  the deterministic pins and double-build byte identity above.
- **Pre-existing unrelated state.** No `src/**` change was made; no unrelated
  stale report or T11.115.3 work was touched or resumed.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=119 elapsed_s=303.969 max_session_s=94.023 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
