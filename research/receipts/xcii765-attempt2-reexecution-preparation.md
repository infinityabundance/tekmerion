# XCII.765 — Attempt-2 answer pin, RSS-cap diagnosis/wrapper, and exact-cap private p384 rehearsal

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`; git operations (commit/push) are left to the orchestrator
  and none were run here.
- supersedes: []
- superseded_by: null

Repository state recorded with `sh tools/receipt_state.sh` before this receipt
was added:

```text
base=18d3faec15361b9475255b335c4c7c4ce72afac3 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Summary

- **T11.119.2 (answer pin).** Restored the historical attempt-2 ARM emitter
  (`3c644e6b…`, 6,174,872 B) from the content-addressed store, re-ran the exact
  sealed-jail emitter command into a new workdir
  (`.bench/t111119/emission-repin/answer.txt`), and reproduced the recorded
  answer **byte for byte**: sha256
  `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`,
  **428,057 B**, rc=0. The existing on-disk answer was verified unchanged by
  hash/size only. The live 0.5.7 emitter was restored afterwards and verified
  at `2f5c4465…` (`emit_x86` unchanged at `ff7512ef…`). Answer text was never
  read.
- **T11.119.1 (diagnosis + RSS cap).** Confirmed `tools/cap.sh` enforces
  **RLIMIT_AS** via `ulimit -v`, not RSS. Attempt-2 peak RSS was 1,831,916 kB
  vs the 2,097,152 kB cap (87.35%, 265,236 kB below the limit), yet the OCaml
  kernel aborted with `Fatal error: allocation failure during minor GC`
  (rc=134). Implemented `tools/cap_rss.sh`, a generic cgroup v2 `memory.max`
  wrapper (default 6G, maximum 16G, `MemorySwapMax=0`, `OOMPolicy=continue`),
  integrated with `tools/cap.sh` lock/preflight/timeout/RLIMIT_AS, with
  fail-closed refusal when the scope cannot be verified. Added permanent
  `tests/test_cap_rss.py` (8 tests, OK). Existing cap tests all pass:
  `cap_defaults` 39/0, `cap_preflight` 9/0, `cap_heavy_lock` 7/0,
  `cap_group_kill` CONTROL PASS.
- **Exact-cap rehearsal.** Ran the private ARM p384 witness cold capture once
  under `tools/cap.sh --timeout 1200 16G -- tools/cap_rss.sh 6G -- ...` with a
  fresh workdir: rc=0, `CheckedVerdict ... status=checked`, cgroup
  `memory.peak_bytes=397033472` (`memory.peak_kb=387728`), cold kernel
  `max_process_vmhwm_kb=315468`, `memory.events.oom_kill=0`.
- **Evidence and decision.** Added
  `research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md` and
  evidence under `research/experiments/xcii765/`.
- **Limits.** This is preparation/rehearsal and answer pinning only: no
  coverage/admission/reserve claim, no protected attempt-2 kernel
  re-execution yet (T11.119.3 is next), no proof access, no anchored/frozen
  modification.

## 2. Files created (bytes + SHA-256)

| File | Bytes | SHA-256 |
|---|---:|---|
| `tools/cap_rss.sh` | 9,596 | `d7e059eddad27bba9e7fff56b14d8112023c6b5a8960b67a051ed1497e8b0800` |
| `tests/test_cap_rss.py` | 10,736 | `f2e0334eb4c18f9039a9ddbe574e0cae34598dc40edac14512eb555714a5abfe` |
| `research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md` | 6,295 | `0cc6206063511d757db8e8a2508f13dbe17a63ceab86bae6bda8df2af329a1b5` |
| `research/experiments/xcii765/cap_diagnosis.txt` | 2,061 | `9c267d203e74aa0c3dd3ff6e7a7815581890cd3ee6f229d676b34e032d279da3` |
| `research/experiments/xcii765/cgroup_verification.txt` | 1,158 | `a433e1176641a209629e9312f6a64942bd06e8b10661dc4ef79ad6769761eb78` |
| `research/experiments/xcii765/private_p384_rehearsal.txt` | 800,411 | `1f6a629974513ee7a8eb9ace8dac71c17002c2177c365bbf7bf4a810411f4deb` |
| `research/experiments/xcii765/repin.json` | 4,036 | `32e07e0468967ddbd4a11c0298ce8a234b5a828ac62fb580f904b286525c58e7` |
| `research/experiments/xcii765/repin.txt` | 3,458 | `a6e3f852248fc30fbf64e3ad5371a5007026b5d40011fe64165fba7499e3f31c` |
| `research/experiments/xcii765/repin.stdout.txt` | 885 | `3ea5492b092d947723d4cefebfac27a5a3d6fe50eeff32754601106c39962b03` |
| `research/experiments/xcii765/repin.stderr.txt` | 236 | `784ccd7739d117588c328e4505108704c613ad78c9ead6037d495406493ea546` |
| `research/experiments/xcii765/repin-sessions.jsonl` | 124 | `8d1fec41f50c4f28c742f1cd87ae92d107cb305546a7ab727261b52c77c1b161` |
| `research/experiments/xcii765/wrapper_tests.txt` | 4,801 | `e180bd2387518256a44ee682fc7e4ccc86ffcdbd106c0ffaf3ed5fa089b8a947` |

This receipt file itself is the only new tracked path not in the table (a file
cannot contain its own digest).

Git-ignored `.bench` working artifacts (not committed): original answer
`.bench/t1111185/emission/answer.txt` (hash/size below unchanged), re-emitted
answer `.bench/t111119/emission-repin/answer.txt` (same hash/size), emitter
backup `.bench/t111119/emit-0.5.7.bak` (`2f5c4465…`), and the rehearsal workdir
`.bench/t111119/private-p384-rehearsal`. Final live emitters were verified:
`target/release/emit` = `2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87`,
`target/release/emit_x86` = `ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014`.

## 3. Cap diagnosis (T11.119.1)

Verbatim from `research/experiments/xcii765/cap_diagnosis.txt`:

```text
$ grep -n "ulimit -v\|RLIMIT_AS\|ulimit -v \"\$kb\"" tools/cap.sh | head -12
17:#   * Per process. Every process in the tree inherits RLIMIT_AS = <MEM> via
18:#     `ulimit -v`, so no single process can exceed the limit. The mechanism was
26:#   * Aggregate memory of the tree. RLIMIT_AS is per-process: a tree of N
84:# Enforcement is RLIMIT_AS via `ulimit -v`. Fail-closed: bad arguments or a
328:if ! ( ulimit -v "$kb" 2>/dev/null ); then
329:  echo "cap.sh: cannot set RLIMIT_AS to ${kb}K; refusing to run uncapped" >&2
360:# execs the command; every descendant inherits both the group and RLIMIT_AS.
372:    ulimit -v "$kb" || { echo "cap.sh: ulimit failed" >&2; exit 3; }
380:    ulimit -v "$kb" || { echo "cap.sh: ulimit failed" >&2; exit 3; }

$ tools/cap.sh 256M -- sh -c "echo ulimit_v=$(ulimit -v); grep \"Max address space\" /proc/self/limits"
cap.sh: preflight memory available_gb=85 requested_cap_kb=262144 required_available_kb=786432 safety_factor=3 verdict=allow override=0
ulimit_v=262144
Max address space         268435456            268435456            bytes
cap.sh: group=362945 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
rc=0

$ tools/cap.sh 128M -- python3 bounded-mmap probe (address-space reservation vs touched RSS)
cap.sh: preflight memory available_gb=85 requested_cap_kb=131072 required_available_kb=393216 safety_factor=3 verdict=allow override=0
rss_maxrss_kb_before 13684
mmap_300mb_failed OSError [Errno 12] Cannot allocate memory
rss_maxrss_kb_after 13684
cap.sh: group=362981 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.026
rc=0

$ python3 extraction of reserve3 attempt-2 cap/peak metadata (non-answer fields only)
cold_capture.cap.limit 2G
cold_capture.kernel_rc 134
cold_capture.kernel_verdict capped
cold_capture.cap.inner_max_process_vmhwm_kb 1831916
cold_capture.cap.inner_sampled_group_peak_rss_kb 1831916
cold_capture.cap.failure Fatal error: allocation failure during minor GC
cap_2G_in_kb 2097152
peak_rss_below_cap_kb 265236
peak_rss_percent_of_cap 87.35
```

Diagnosis: the 2G limit was an address-space (RLIMIT_AS) limit; the recorded
attempt-2 peak RSS (1,831,916 kB) was 87.35% of and 265,236 kB below the
2,097,152 kB limit, while the OCaml runtime's virtual reservation hit the
address-space ceiling and aborted the minor GC (rc=134). A separate 300 MB
mmap probe failed at only 13,684 kB max RSS, demonstrating the distinction.

## 4. Cgroup v2 user-scope verification

Verbatim from `research/experiments/xcii765/cgroup_verification.txt`:

```text
=== cgroup v2 user-scope verification ===
$ systemctl --user is-system-running
degraded

$ cat /proc/self/cgroup
1:net_cls:/
0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@0ddde7fe4e0b4b05a8b8082c9704f3b9.service
$ findmnt -no FSTYPE,OPTIONS /sys/fs/cgroup
cgroup2 rw,nosuid,nodev,noexec,relatime,nsdelegate,memory_recursiveprot,memory_hugetlb_accounting

$ systemd-run --user --scope -p MemoryMax=1G -p MemorySwapMax=0 -- sh -c "...read memory.max/swap.max/current/peak/events..."
cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p363045-i382133.scope
cgroup_dir=/sys/fs/cgroup/user.slice/user-1000.slice/user@1000.service/app.slice/run-p363045-i382133.scope
memory.max=1073741824
memory.swap.max=0
memory.current=1658880
memory.peak=2072576
memory.events:
low 0
high 0
max 0
oom 0
oom_kill 0
oom_group_kill 0
sock_throttled 0
rc=0

$ systemd-run --user --scope -p MemoryMax=128M -p MemorySwapMax=0 -p OOMPolicy=continue -- sh -c "bounded 300MB Python allocation; report rc/memory.peak/memory.events"
inner_rc=137
memory.max=134217728
memory.peak=134217728
max 38
oom 1
oom_kill 1
oom_group_kill 0
outer_rc=137
```

`MemorySwapMax=0` was confirmed applied (`memory.swap.max=0`) and the scope's
`memory.max`, `memory.peak`, `memory.current`, and `memory.events` are readable
inside the scope. The 128M scope OOM-killed the bounded allocation (`rc=137`,
`oom_kill=1`). `OOMPolicy=continue` is required so the scope's reporting shell
remains alive to read `memory.peak`/`memory.events` after an OOM kill.

## 5. Wrapper tests (new + existing cap tests)

Commands and verbatim output from `research/experiments/xcii765/wrapper_tests.txt`:

```text
=== syntax ===
bash -n tools/cap_rss.sh: ok

=== python3 tests/test_cap_rss.py ===
test_allocation_over_cap_is_oom_killed (__main__.CapRssTests.test_allocation_over_cap_is_oom_killed) ... ok
test_arguments_and_exit_status_passthrough (__main__.CapRssTests.test_arguments_and_exit_status_passthrough) ... ok
test_at_most_one_heavy_session (__main__.CapRssTests.test_at_most_one_heavy_session) ... ok
test_default_cap_is_6g (__main__.CapRssTests.test_default_cap_is_6g) ... ok
test_invalid_limit_or_missing_command_refused (__main__.CapRssTests.test_invalid_limit_or_missing_command_refused) ... ok
test_refuses_limit_above_16g (__main__.CapRssTests.test_refuses_limit_above_16g) ... ok
test_small_allocation_succeeds_under_128m (__main__.CapRssTests.test_small_allocation_succeeds_under_128m) ... ok
test_unavailable_enforcement_refuses_without_running (__main__.CapRssTests.test_unavailable_enforcement_refuses_without_running) ... ok

----------------------------------------------------------------------
Ran 8 tests in 2.399s

OK
rc=0

=== bash tests/cap_defaults.sh ===
...
cap_defaults tests: 39 passed, 0 failed
ALL PASS
rc=0

=== bash tests/cap_preflight.sh ===
PASS: case 1: available=108G cap=12G -> allow and command ran
PASS: case 2: available=20G cap=12G -> refuse (exit 3), command not run
PASS: case 3: available=36G == 3x cap=12G -> allow
PASS: case 4: available=35G < 3x cap=12G -> refuse
PASS: case 5: available=20G cap=12G CAP_GUARD_OVERRIDE=1 -> override_allow
PASS: case 6: available=108G cap=12G CAP_GUARD_OVERRIDE=1 -> allow override=1
PASS: case 7: available=48G == 3x cap=16G -> allow and command ran
PASS: case 8: available=47G < 3x cap=16G -> refuse (exit 3), command not run
PASS: case 9: missing MEM -> usage refusal (exit 2)

cap_preflight tests: 9 passed, 0 failed
ALL PASS
rc=0

=== bash tests/cap_heavy_lock.sh ===
PASS: case A: concurrent cap.sh refused before launch (rc=75)
PASS: case A: first session completed normally (rc=0)
PASS: case B: lock released after command, next cap.sh allowed
PASS: case C: nested cap.sh allowed under the outer active session
PASS: case D: mkdir fallback removed stale lock (dead pid 369355) and ran
PASS: case E: mkdir fallback refused concurrent session (rc=75)
PASS: case E: mkdir lock released after holder completed

cap_heavy_lock tests: 7 passed, 0 failed
ALL PASS
rc=0

=== bash tests/cap_group_kill.sh ===
cap.sh: preflight memory available_gb=85 requested_cap_kb=524288 required_available_kb=1572864 safety_factor=3 verdict=allow override=0
Out of memory during evaluation.
Terminated                 sleep 300
cap.sh: TIMEOUT after 3s; process group 369896 signalled (TERM then KILL)
cap.sh: group=369896 rc=124 sampled_group_peak_rss_kb=11028 max_process_vmhwm_kb=6544 elapsed_s=4.029
CONTROL cap_rc=124
CONTROL parent_pid=369896 child_pid=369898
CONTROL recorded:
CONTROL   CHILD_STATUS=2
CONTROL   PARENT_SLEEPING=369896
CONTROL   PARENT_TERM=143
CONTROL alive_after=0
CONTROL ps_after:
    PID    PGID STAT COMMAND
CONTROL PASS
rc=0
```

(`cap_defaults.sh` full 39-line PASS list is in the evidence file; the summary
line is quoted verbatim.)

`tools/cap_rss.sh` is generic (no task-specific names): default RSS cap 6G,
parameterised via positional `<MEM>` or `--cap`, refuses any limit or
`--as-cap` above 16G, validates that the scope's `memory.max` equals the
requested bytes and `memory.swap.max=0` before running the command, preserves
arguments and exit codes, and reports cgroup `memory.peak`/`memory.events`
alongside the existing `cap.sh` summary line. Standalone use re-execs through
`tools/cap.sh` (heavy-session lock exit 75, 3x preflight, timeout/group kill,
RLIMIT_AS); use under `tools/cap.sh` reuses the outer session.

## 6. T11.119.2 answer re-emission pin (hash/size only)

No answer text was read; only `sha256sum`, `wc -c`, and command output/metadata
were used. Evidence: `research/experiments/xcii765/repin.json` and
`repin.txt` plus `repin.stdout.txt`/`repin.stderr.txt`.

```text
$ sha256sum .bench/t1111185/emission/answer.txt
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t1111185/emission/answer.txt
$ wc -c .bench/t1111185/emission/answer.txt
428057 .bench/t1111185/emission/answer.txt

$ sha256sum .bench/t111119/emission-repin/answer.txt .bench/t1111185/emission/answer.txt
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t111119/emission-repin/answer.txt
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t1111185/emission/answer.txt
$ wc -c .bench/t111119/emission-repin/answer.txt .bench/t1111185/emission/answer.txt
428057 .bench/t111119/emission-repin/answer.txt
428057 .bench/t1111185/emission/answer.txt
856114 total

$ python3 tools/frozen_artifact.py restore --manifest research/sealed/frozen.json --store research/sealed/artifacts --digest 3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9 --to target/release/emit
restore=ok name=- digest=3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9 bytes=6174872 to=target/release/emit
$ sha256sum target/release/emit
3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9  target/release/emit

$ python3 tools/frozen_artifact.py restore --manifest research/sealed/frozen.json --store research/sealed/artifacts --digest ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1 --to /tmp/xcii765-restore/emit_x86.hist
restore=ok name=- digest=ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1 bytes=6321592 to=/tmp/xcii765-restore/emit_x86.hist

Re-emission command (new workdir/answer; original untouched):
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/research/experiments/xcii765/repin-sessions.jsonl TEKMERION_JAIL_SEALED_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/guard-manifest.json TEKMERION_JAIL_FREEZE_ATTESTATION=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/freeze-attestation.json tools/cap.sh --timeout 900 2G -- tools/sealed_jail.sh arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arm .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt .bench/t111119/emission-repin/answer.txt .bench/t111119/emission-repin

rc=0
stdout (verbatim; no answer content):
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=6 last=201
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=80 total=346
wrote /mnt/1tb_kingston/Tekmerion/.bench/t111119/emission-repin/answer.txt mode=answer task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT accumulate=[7, 8, 9, 10, 11, 12, 19, 21, 23, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 40, 42, 45, 46, 47, 48, 49, 51, 53, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 70, 72, 75, 76, 77, 78, 79, 81, 83, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 100, 102, 105, 106, 107, 108, 109, 111, 113, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 130, 132, 135, 136, 137, 138, 139, 141, 143, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 160, 162, 165, 166, 167, 168, 169, 171, 173, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 190, 192, 195, 196, 197, 198] bytes=428057
stderr (verbatim):
cap.sh: preflight memory available_gb=85 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
cap.sh: group=356131 rc=0 sampled_group_peak_rss_kb=8856 max_process_vmhwm_kb=6376 elapsed_s=0.051

Post-run 0.5.7 emitter restore:
$ python3 tools/frozen_artifact.py restore --manifest research/sealed/frozen.json --store research/sealed/artifacts --name emit --to target/release/emit
restore=ok name=emit digest=2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87 bytes=6174872 to=target/release/emit
$ sha256sum target/release/emit target/release/emit_x86
2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87  target/release/emit
ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014  target/release/emit_x86
```

Re-emitted answer sha256
`7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`,
428,057 B: **byte-for-byte match** with the recorded attempt-2 answer. The
existing answer file was never overwritten.

## 7. Exact-cap private ARM p384 rehearsal

Development rehearsal only (not protected spend/coverage admission). Full
verbose output is `research/experiments/xcii765/private_p384_rehearsal.txt`
(800,411 B, sha256 `1f6a629974513ee7a8eb9ace8dac71c17002c2177c365bbf7bf4a810411f4deb`).

Pre-run resources and guard (verbatim):

```text
2026-12-19T08:24:51Z
               total        used        free      shared  buff/cache   available
Mem:             125          40          55           0          28          85
Swap:            125           0         125
               total        used        free      shared  buff/cache   available
Mem:          128480       41007       57325         702       29627       87472
Swap:         128479           1      128478
mem_guard: available_gb=85 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=28 chosen_gb=6 verdict=allow reason=ok
```

Pre-run witness answer (hash/size only):

```text
9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824  .bench/t111172/answers/bignum_tomont_real_p384.answer
428113 .bench/t111172/answers/bignum_tomont_real_p384.answer
```

Exact command (cold, sequential, once, under exact 6G RSS cap + 16G outer
RLIMIT_AS cap):

```text
tools/cap.sh --timeout 1200 16G -- tools/cap_rss.sh 6G -- python3 tools/sealed_clean_capture.py --mode cold --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --answer .bench/t111172/answers/bignum_tomont_real_p384.answer --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json --workdir .bench/t111119/private-p384-rehearsal --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC --cap 16G --timeout 900
```

Key verbatim result lines:

```text
cap.sh: preflight memory available_gb=85 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
mode=sealed-clean-cold
image_manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e
image_freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01
cold_bin=/mnt/1tb_kingston/Tekmerion/.bench/t111119/private-p384-rehearsal/cold_build/sealed_clean_cold.exe sha256=57b5711e3e78985af8c8f1433992ef03e793ef6b55369d83bf37be394cf56bd2
plugin=/mnt/1tb_kingston/Tekmerion/.bench/t111119/private-p384-rehearsal/plugin_build/sealed_plugin.cmxs sha256=3a6c76141772b4ae7a7ab9b1318cf1f933e3b7bdc1b49752217d1b270fcb9640
isolation_kernel_state_constants=1108
isolation_kernel_state_axioms=3
isolation_kernel_state_definitions=1050
cold_pid=364239
cold_wall_s=41.465918
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
CheckedVerdict theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 answer_sha256=9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT
===KERNEL ATTEMPT=== attempts=1 final=1 outcome=checked hand_choice_count=0
===KERNEL ATTEMPT=== attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t111119/private-p384-rehearsal/run/verdict.attempt1.transcript sha256=ee9122ef6d486641beeada7868ba4d3ba0bf0eb46e8680a94ebe6e4a866b0803 failure_class=- message_bytes=- message_lines=-
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p363334-i335182.scope rss_cap_bytes=6442450944 rss_cap=6G rc=0 memory.max=6442450944 memory.swap.max=0 memory.peak_bytes=397033472 memory.peak_kb=387728 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0
cap.sh: group=363309 rc=0 sampled_group_peak_rss_kb=98960 max_process_vmhwm_kb=33440 elapsed_s=50.847
=== rehearsal rc=0 wall_elapsed_s=51 ===
```

Inner cold cap line (from same log): `cap.sh: group=364275 rc=0
sampled_group_peak_rss_kb=315468 max_process_vmhwm_kb=315468 elapsed_s=41.463`.

True peak RSS of the whole tree from the cgroup:
`memory.peak_bytes=397033472` = **387,728 kB** (~378.6 MiB), well under the
6G cap (6,442,450,944 B); `memory.events.oom_kill=0`; no cap fired. The cold
kernel's per-process peak `VmHWM` was 315,468 kB (consistent with the XCII.727
run's 315,196 kB). Elapsed wall time 51 s; rc=0; verdict `status=checked`.
Post-run witness answer hash/size remained
`9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824` /
428,113 B. The answer was never read; human proofs were not read.

## 8. Proof exposure status

```text
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 362,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 357,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 3,
      "entries_all_locked": null,
      "exists": true,
      "files": 674,
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
    }
  ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json",
  "state_manifest_used_for_locked": false
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Proof exposure log remains 0 lines; `content_read=false`; all proof roots
locked.

## 9. Blob-size check (< 8,388,608 B)

```text
800411 research/experiments/xcii765/private_p384_rehearsal.txt
10736 tests/test_cap_rss.py
9596 tools/cap_rss.sh
6295 research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md
4801 research/experiments/xcii765/wrapper_tests.txt
4036 research/experiments/xcii765/repin.json
3458 research/experiments/xcii765/repin.txt
2061 research/experiments/xcii765/cap_diagnosis.txt
1158 research/experiments/xcii765/cgroup_verification.txt
885 research/experiments/xcii765/repin.stdout.txt
236 research/experiments/xcii765/repin.stderr.txt
124 research/experiments/xcii765/repin-sessions.jsonl
```

Maximum touched-file size is 800,411 B, well below 8,388,608 B. This receipt
is small text and also below the limit.

## 10. Scope, honesty, and explicit limits

- No coverage, admission, reserve, or theorem-status claim is made. The
  private p384 rehearsal is a development rehearsal only, not protected spend
  or coverage admission.
- No OTS-anchored file (`*.ots`, reserve3 preregistration/run-result/void
  record), `TODO.md`, coverage/evidence ledger, reserve count,
  `research/sealed/frozen.json`, or proof tree was modified.
- No protected attempt-2 kernel re-execution was run; that is T11.119.3 (next),
  which must be preregistered and OTS-anchored before running under the 6G
  cgroup RSS cap.
- Answer privacy: the attempt-2 answer and the private witness answer were
  handled hash/size only; no answer text was read or printed. The re-emission
  stdout contains only the route/wrote metadata line.
- No human proofs or proof sources were read; proof exposure log = 0 lines.
- Live `target/release/emit` and `emit_x86` were restored to the 0.5.7 digests
  after the temporary historical-emitter restoration; no permanent binary
  modification remains.
- `tools/cap.sh` itself was not modified; existing behavior and tests are
  preserved.

## 11. Focused checks

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
rc=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
rc=0
```
