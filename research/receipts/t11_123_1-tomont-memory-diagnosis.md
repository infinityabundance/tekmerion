# T11.123.1 / T11.123.2 / T11.122.2 / T11.121.3 — Stage 0 `tomont_p384` memory diagnosis receipt

- **Date:** 2026-12-19
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `3be041aa10df8b477de2787d85b26f9a81aa4040`
- **Scope:** development-only Stage 0 measurement of the spent
  `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` development row,
  mathematical memory ledger/tool/tests, and evidence-driven remediation
  plan. No commit, push, or `TODO.md` edit was performed by this subagent;
  the orchestrator verifies and publishes.
- **Authorization:** `research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md`
  (`authorized-max-gb: 23`, development diagnosis only; no sealed attempt, no
  retry spend, no coverage/admission/reserve change; Decision 0025 is
  preserved unchanged and was not reused as authority).
- **Answer text rule:** the pinned answer
  `/mnt/1tb_kingston/Tekmerion/.bench/t1111185/emission/answer.txt` was only
  hashed and `stat`-ed (`text_read: false`; sha256
  `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`,
  428,057 bytes). No answer text or proof text was read or printed. A
  disposable development `--mode phase` answer was generated from the public
  query/object into `.bench/t11_123_1/...` and patched programmatically in
  memory to insert measurement-only markers; its text was never printed or
  committed.
- **Protected paths:** never read. Each capture manifest records
  `upstream_proof=.../proofs/...ml reachable=no read=no`.
  `research/axis-a/proof-consultations.jsonl` has `0` lines (sha256 of empty
  file `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`).
  `python3 tools/proof_access.py status` reports `"content_read": false`,
  `"locked": true`, `"exposure_log": "research/axis-a/proof-consultations.jsonl"`.

## 1. Deliverables changed or added

Working-tree additions (all untracked; no tracked file modified:
`git diff --stat` and `git diff --cached --stat` are empty):

- `tools/tomont_memory_probe.ml` — measurement-only OCaml probe (heap/GC,
  sharing/term statistics, RSS/PSS/VM, cgroup metrics, object records,
  optional Memprof sites, optional trace stages).
- `tools/tomont_memory_diagnosis.py` — diagnosis harness wrapper
  (`--full-gc`, `--objects`, `--trace`, `--skip-decoded`, `--policy reserve`,
  `--decision`, `--rss-log`, `--pinned-answer`, memprof options; patches
  measurement-only markers into the throw-away phase answer; never prints
  answer text).
- `tools/memory_ledger.py` — deterministic mathematical memory ledger
  (`build`, `check`, `validate`, `adjudicate`, `gate`; schema
  `tekmerion.mathematical-memory-ledger/v1`).
- `tests/test_memory_ledger.py` — focused tests (11 tests).
- `research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md` —
  development-only 23G authorization.
- `research/receipts/t11_123_1-spent-dev-manifest.json` — spent-row manifest
  citing decision 0028.
- `research/receipts/t11_123_1-measurements/*.json` — five compact
  measurement files (all <8 MiB; see sizes in Section 8).
- `research/receipts/t11_123_1-rss/*.jsonl` — 1 s cgroup sample logs for the
  five runs (all <8 MiB).
- `research/axis-a/mathematical-memory-ledger.json` — generated ledger
  (7,911,294 bytes; sha256
  `1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82`).
- `research/axis-a/mathematical-memory-ledger.md` — generated human summary
  (40,643 bytes).
- `research/receipts/t11_123_1-tomont-memory-diagnosis.md` — this receipt.

The pre-existing partial harness/probe was preserved under
`.bench/t11_123_1/original/` (gitignored).

## 2. Host snapshot, policy, and exact capped commands

### 2.1 Host state

Decision-time snapshot recorded in decision 0028 (2026-12-19, read-only):
`MemTotal 131564140 kB`, `MemAvailable 84814332 kB`, `SwapTotal 131563516 kB`,
`SwapFree 131029692 kB`, swap device `/dev/zram0` active, PSI memory
`some/full avg60=0.05`, `mem_policy.py audit --policy reserve --cap-kb
24117248 --cgroup-only` returned `verdict=allow`, `max_safe_cap_gb=72`,
`cgroup_v2=yes`, `cgroup_memory_controller=yes`, `swap_active=yes`. Because
swap was active and the interactive editor was an existing large host
consumer (~22–23 GiB PSS per the decision record), `--exclusive-host` was
ineligible and **not** used; the validated reserve policy was used with
`memory.swap.max=0` enforced on the transient cgroup.

Current snapshot at receipt-writing time:

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          46          22           0          57          79
Swap:            125           0         124

$ grep -E 'MemTotal|MemAvailable|SwapTotal|SwapFree' /proc/meminfo
MemTotal:       131564140 kB
MemAvailable:    82944812 kB
SwapTotal:      131563516 kB
SwapFree:       131031272 kB

$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1112646
full avg10=0.00 avg60=0.00 avg300=0.00 total=1106799
```

Run-time preflight lines actually recorded in `.bench/t11_123_1/*/capture.log`:

```text
target_run (tomont_p384_full, 23G reserve):
mem_policy: policy=reserve exclusive_host=0 cap_bytes=24696061952 cap_kb=24117248 available_bytes=86576766976 available_kib=84547624 available_gib=80.631 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=33285996544 required_available_kb=32505856 max_safe_cap_bytes=77986832384 max_safe_cap_gb=72 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service cgroup_current_bytes=76535599104 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none

target_trace_23g (tomont_p384_trace_23g, 23G reserve):
mem_policy: policy=reserve exclusive_host=0 cap_bytes=24696061952 cap_kb=24117248 available_bytes=85782237184 available_kib=83771716 available_gib=79.891 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=33285996544 required_available_kb=32505856 max_safe_cap_bytes=77192302592 max_safe_cap_gb=71 psi_some_avg10=0.05 psi_full_avg10=0.05 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service cgroup_current_bytes=76166594560 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none

target_trace_run (tomont_p384_trace_4g, 4G legacy):
cap.sh: preflight memory available_gb=80 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0

dev_run (dev_real_p384, 2G legacy):
cap.sh: preflight memory available_gb=80 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0

dev_memprof_run (dev_real_p384_memprof, 2G legacy):
cap.sh: preflight memory available_gb=79 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
```

All runs used `tools/cap_rss.sh` (cgroup v2 `memory.max`, `memory.swap.max=0`,
cgroup-only contract, fail-closed preflight) and one heavy process at a time.
The 23G runs used `--policy reserve --decision
research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md`.

### 2.2 Exact recorded commands (from each measurement `meta.run.command`)

```text
dev_real_p384:
/mnt/1tb_kingston/Tekmerion/tools/cap_rss.sh --timeout 600 --rss-log /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_run/rss-samples.jsonl 2G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_run/prof_lib --extra-module tek_mem_probe --answer /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_run/prof.answer --object /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/sealed-manifest.json --cap 2G --timeout 480 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_run/capture

dev_real_p384_memprof:
/mnt/1tb_kingston/Tekmerion/tools/cap_rss.sh --timeout 420 --rss-log /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_memprof_run/rss-samples.jsonl 2G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_memprof_run/prof_lib --extra-module tek_mem_probe --answer /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_memprof_run/prof.answer --object /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/sealed-manifest.json --cap 2G --timeout 360 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_memprof_run/capture

tomont_p384_full:
/mnt/1tb_kingston/Tekmerion/tools/cap_rss.sh --timeout 1300 --policy reserve --decision /mnt/1tb_kingston/Tekmerion/research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md --rss-log /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_run/rss-samples.jsonl 23G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_run/prof_lib --extra-module tek_mem_probe --answer /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_run/prof.answer --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/harness-manifest-jail.json --cap 23G --timeout 1200 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_run/capture

tomont_p384_trace_4g:
/mnt/1tb_kingston/Tekmerion/tools/cap_rss.sh --timeout 700 --rss-log /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_run/rss-samples.jsonl 4G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_run/prof_lib --extra-module tek_mem_probe --answer /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_run/prof.answer --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/harness-manifest-jail.json --cap 4G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_run/capture

tomont_p384_trace_23g:
/mnt/1tb_kingston/Tekmerion/tools/cap_rss.sh --timeout 300 --policy reserve --decision /mnt/1tb_kingston/Tekmerion/research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md --rss-log /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_23g/rss-samples.jsonl 23G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_23g/prof_lib --extra-module tek_mem_probe --answer /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_23g/prof.answer --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/harness-manifest-jail.json --cap 23G --timeout 240 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_23g/capture
```

### 2.3 Run outcomes (from measurement `meta.run`, `parsed.cap_lines`, `parsed.rss_summary`)

| measurement | cap / policy | rc | wall_s | cgroup `memory.peak_bytes` | `memory.events` max/oom/oom_kill | outcome |
|---|---|---:|---:|---:|---|---|
| `dev_real_p384` | 2G legacy | 0 | 170.2185 | 397,303,808 | 0 / 0 / 0 | checked verdict (`P_TOMONT_REAL_P384_CORRECT`), rc 0 |
| `dev_real_p384_memprof` | 2G legacy | 0 | 137.9677 | 713,015,296 | 0 / 0 / 0 | checked verdict, rc 0 |
| `tomont_p384_full` | 23G reserve (0028) | 5 | 1212.2946 | 12,292,866,048 | 0 / 0 / 0 | probe inner timeout 1200 s (`cap.sh` inner rc=124 elapsed_s=1201.035); cap **not** hit |
| `tomont_p384_trace_4g` | 4G legacy | 5 | 68.7684 | 4,294,967,296 | 3613 / 1 / 1 | OOM-killed at 4 GiB (inner `cap.sh` rc=137 elapsed_s=58.554); sealed capture refused |
| `tomont_p384_trace_23g` | 23G reserve (0028) | 137 | 110.9368 | 24,696,061,952 | 1650 / 3 / 3 | OOM-killed at exact 23 GiB cap; sealed capture refused |

Exact cap summary lines (from `parsed.cap_lines`):

```text
tomont_p384_full:
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p1024725-i994788.scope rss_cap_bytes=24696061952 rss_cap=23G rc=5 memory.max=24696061952 memory.swap.max=0 memory.peak_bytes=12292866048 memory.peak_kb=12004752 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_run/rss-samples.jsonl rss_samples=1214 rss_sampler_rc=0 decision=/mnt/1tb_kingston/Tekmerion/research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md rlimit_as=unlimited
cap.sh: group=1025626 rc=124 sampled_group_peak_rss_kb=11696992 max_process_vmhwm_kb=11700224 elapsed_s=1201.035 rlimit_as=disabled

tomont_p384_trace_4g:
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p1107330-i1116124.scope rss_cap_bytes=4294967296 rss_cap=4G rc=5 memory.max=4294967296 memory.swap.max=0 memory.peak_bytes=4294967296 memory.peak_kb=4194304 memory.events.max=3613 memory.events.oom=1 memory.events.oom_kill=1 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_run/rss-samples.jsonl rss_samples=70 rss_sampler_rc=0 decision=none rlimit_as=unlimited
cap.sh: group=1108252 rc=137 sampled_group_peak_rss_kb=4157092 max_process_vmhwm_kb=4160932 elapsed_s=58.554 rlimit_as=disabled

tomont_p384_trace_23g:
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p1112627-i1005984.scope rss_cap_bytes=24696061952 rss_cap=23G rc=137 memory.max=24696061952 memory.swap.max=0 memory.peak_bytes=24696061952 memory.peak_kb=24117248 memory.events.max=1650 memory.events.oom=3 memory.events.oom_kill=3 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/target_trace_23g/rss-samples.jsonl rss_samples=111 rss_sampler_rc=137 decision=/mnt/1tb_kingston/Tekmerion/research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md rlimit_as=unlimited
cap.sh: group=1112598 rc=137 sampled_group_peak_rss_kb=71360 max_process_vmhwm_kb=18848 elapsed_s=110.928 rlimit_as=disabled

dev_real_p384:
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p1012489-i1005155.scope rss_cap_bytes=2147483648 rss_cap=2G rc=0 memory.max=2147483648 memory.swap.max=0 memory.peak_bytes=397303808 memory.peak_kb=387992 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_run/rss-samples.jsonl rss_samples=172 rss_sampler_rc=0 decision=none rlimit_as=unlimited

dev_real_p384_memprof:
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p1121429-i1006207.scope rss_cap_bytes=2147483648 rss_cap=2G rc=0 memory.max=2147483648 memory.swap.max=0 memory.peak_bytes=713015296 memory.peak_kb=696304 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_123_1/dev_memprof_run/rss-samples.jsonl rss_samples=139 rss_sampler_rc=0 decision=none rlimit_as=unlimited
```

## 3. Provenance notes (probe/harness evolution and input hashes)

The probe source was extended only between runs, with measurement-only changes:

- `0db2c8729f5fe780e0ce635908002c1bad6293245c3ec4507dd16f100c6d9f53` —
  `dev_real_p384` and `tomont_p384_full`.
- `e040b67e57a2783d76d06bee0bf9bbc22fef19fe57b73be638ff2eaef0d58ac6` —
  `tomont_p384_trace_4g` and `tomont_p384_trace_23g`; diff adds only the
  `TEK_MEM_PROBE_SKIP_DECODED` filter so decoded markers are not emitted.
- `606d4223a61283fe6f693f0f19c3fe3631e4307f9715fdd9d93587d76f86faa5` —
  `dev_real_p384_memprof` and current `tools/tomont_memory_probe.ml`; diff
  adds only Memprof site frame label capture/formatting.

No non-Memprof emitted field changed across these revisions; the target
trace and full runs therefore report identical probe semantics for the terms,
GC, RSS and cgroup fields used in the ledger. Harness metadata fields
`object_bytes`, `query_bytes`, and `rust_allocation_profiler` were added after
the earlier runs, so the measurement JSONs record `null`/absent for them. The
sizes recorded directly by `stat -c %s` at receipt time are:

```text
1952  .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o          (spent-row object)
639   research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt
1432  research/dev-corpus/tomont-real/bignum_tomont_real_p384.o
727   research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt
```

Input hashes (from `sha256sum` and measurement `meta`):

```text
object_sha256 (spent)     ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da
query/statement_sha256    d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5
manifest_sha256           16963cafe2363c5e61884b46b81474f2e931937eb599a878c1e911cc9fe0a328
emitter_sha256            70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f
phase_answer              430,608 bytes; sha256 0a9689d0e8922bdefca4fc9bd3c2e12e87fe48aa60a724f9f3c6655442954538
pinned_answer             428,057 bytes; sha256 7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901; text_read=false
```

`dev_real_p384`/`dev_real_p384_memprof` used the dev-corpus object
`b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338` and
statement `c417de2a5c04301292e06191c281e4e3014b763555461a1f8126248827c628f0`.
Both dev runs returned a checked verdict:

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

## 4. Ledger build/validate/adjudicate/check output (verbatim)

```text
$ python3 tools/memory_ledger.py build \
  --measurement research/receipts/t11_123_1-measurements/dev_real_p384.json \
  --measurement research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json \
  --measurement research/receipts/t11_123_1-measurements/tomont_p384_full.json \
  --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json \
  --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json \
  --out-json research/axis-a/mathematical-memory-ledger.json \
  --out-md research/axis-a/mathematical-memory-ledger.md
memory_ledger: build=ok workloads=5 inputs=5 bytes=7911294 sha256=1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82
rc=0
7911294 research/axis-a/mathematical-memory-ledger.json
40643 research/axis-a/mathematical-memory-ledger.md

$ python3 tools/memory_ledger.py validate --ledger research/axis-a/mathematical-memory-ledger.json
memory_ledger: validate=ok schema=tekmerion.mathematical-memory-ledger/v1 workloads=5
validate_rc=0

$ python3 tools/memory_ledger.py adjudicate --ledger research/axis-a/mathematical-memory-ledger.json
memory_ledger: adjudicate=ok ledger_sha256=1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82 workloads=5
adjudicate_rc=0

$ python3 tools/memory_ledger.py check --ledger research/axis-a/mathematical-memory-ledger.json \
  --measurement research/receipts/t11_123_1-measurements/dev_real_p384.json \
  --measurement research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json \
  --measurement research/receipts/t11_123_1-measurements/tomont_p384_full.json \
  --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json \
  --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json
memory_ledger: check=ok sha256=1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82 bytes=7911294
check_rc=0
```

## 5. Measurements and phase tables (from the ledger report)

### 5.1 Workload peaks (verbatim from `research/axis-a/mathematical-memory-ledger.md`)

| workload | task | markers | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | peak sharing | alloc (GiB) | hotspot |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| tomont_p384 | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | 1504 | 315.526 | 208.755 | 351.797 | 11723.391 | 2.174446 | 62.549 | one_arithmetic_call_allocates_gigabytes |
| tomont_p384_trace | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | 307 | 416.623 | - | 497.918 | 4096.000 | 3.666692 | 43.203 | one_arithmetic_call_allocates_gigabytes |
| tomont_p384_trace_23g | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | 308 | 20550.350 | - | 20855.332 | 23552.000 | 3.666692 | 134.620 | one_arithmetic_call_allocates_gigabytes |
| dev_real_p384 | `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` | 320 | 153.149 | 100.385 | 231.531 | 378.898 | 3.816796 | 21.584 | smooth_live_growth_from_retained_state |
| dev_real_p384_memprof | `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` | 320 | 452.596 | - | 648.188 | 679.984 | 3.816796 | 84.216 | mixed_or_insufficient_evidence |

### 5.2 Phase accounting (verbatim from the generated ledger)

#### `tomont_p384` (full detailed run; cap 23G, inner timeout)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.379592 | 8.254 | 168.378 | 49.123 | 168.378 | 49.132 | 230.711 | 262.070 | 407/601 | 1.506266 | 0.291742 |
| symbolic_simulation | 202 | 21.243426 | 5580.046 | 49.221 | 78.497 | 78.497 | 76.562 | 230.719 | 263.734 | 4820/26292 | 5.532828 | 1.594777 |
| post_simulation_finalisation | 4 | 0.470061 | 194.262 | 78.698 | 77.026 | 81.824 | 76.001 | 230.719 | 261.270 | 4870/25766 | 5.454797 | 0.97876 |
| bridge_arithmetic_normalisation | 1287 | 1120.710623 | 57768.964 | 77.163 | 213.121 | 315.526 | 208.755 | 351.750 | 389.516 | 17931/38990 | 5.594327 | 2.761941 |
| bridge_final_justification | 4 | 2.077599 | 391.305 | 213.960 | 211.011 | 213.960 | 208.272 | 351.797 | 388.539 | 12943/47458 | 3.666692 | 0.986218 |

Important timing caveat: this full run enabled `--full-gc auto`, which
performed a full major collection and term-graph measurement at all 1504
markers (including 1286 `bridge:decoded:*` markers). Cumulative `gc_full_ms`
at the last marker is 168.069839 s of 1148.271491 s wall; the remaining wall
in the bridge normalisation phase is probe graph analysis over decoded
markers. The trace runs with `--skip-decoded --full-gc off` reach the same
hotspot in about 20 s. Memory-shape measurements from this run are valid;
its wall times are instrumentation-heavy and must not be read as solver
performance.

#### `tomont_p384_trace` (the 4G run, file `tomont_p384_trace_4g.json`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.017729 | 8.238 | 166.437 | 167.338 | 167.338 | - | 230.305 | 259.801 | 407/601 | 1.506266 | 1.005415 |
| symbolic_simulation | 202 | 6.709473 | 5550.701 | 167.566 | 187.691 | 187.691 | - | 243.531 | 274.488 | 4820/26292 | 5.532828 | 1.120099 |
| post_simulation_finalisation | 4 | 0.207939 | 193.790 | 189.863 | 191.612 | 191.612 | - | 243.531 | 273.531 | 4870/25766 | 5.454797 | 1.009212 |
| bridge_arithmetic_normalisation | 1 | 0.0 | 0.000 | 192.476 | 192.476 | 192.476 | - | 243.531 | 273.387 | 4336/24257 | 5.594327 | 1.0 |
| bridge_final_justification | 93 | 1.912854 | 418.425 | 415.226 | 416.623 | 416.623 | - | 497.918 | 528.941 | 12943/47458 | 3.666692 | 1.003365 |

#### `tomont_p384_trace_23g` (23G reserve run)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.017969 | 8.238 | 170.352 | 168.477 | 170.352 | - | 230.996 | 259.352 | 407/601 | 1.506266 | 0.988995 |
| symbolic_simulation | 202 | 6.687623 | 5550.702 | 167.925 | 189.116 | 189.624 | - | 244.016 | 274.145 | 4820/26292 | 5.532828 | 1.12619 |
| post_simulation_finalisation | 4 | 0.218264 | 193.790 | 189.268 | 193.098 | 193.098 | - | 244.016 | 273.676 | 4870/25766 | 5.454797 | 1.020234 |
| bridge_arithmetic_normalisation | 1 | 0.0 | 0.000 | 193.700 | 193.700 | 193.700 | - | 244.016 | 273.406 | 4336/24257 | 5.594327 | 1.0 |
| bridge_final_justification | 94 | 46.648211 | 94029.671 | 406.424 | 20550.350 | 20550.350 | - | 20855.332 | 20924.660 | 12943/47458 | 3.666692 | 50.563861 |

Note on the `trace_23g` table: the last phase row covers markers up to the
final recorded marker seq 308 (`bridge:force_atom:prove:entry:46`), which
already includes the retained live heap left by the preceding arithmetic
call. The cgroup peak of 24,696,061,952 B (23 GiB) occurs after that last
marker; the last 1 s cgroup sample before the kill was 21,943,984,128 B
(`cg_peak_bytes` at seq 308). The kill drove `memory.events.max=1650`,
`oom=3`, `oom_kill=3`, `rc=137`.

#### `dev_real_p384` (synthetic real-p384 development workload, 2G cap)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.375921 | 9.059 | 153.149 | 49.216 | 153.149 | 49.225 | 231.449 | 261.168 | 475/669 | 1.432548 | 0.321358 |
| symbolic_simulation | 225 | 27.797681 | 9105.570 | 49.322 | 99.304 | 99.304 | 94.913 | 231.457 | 264.344 | 5627/41254 | 8.191288 | 2.013388 |
| post_simulation_finalisation | 4 | 0.660761 | 616.343 | 99.490 | 95.266 | 113.912 | 94.187 | 231.457 | 262.562 | 5301/40110 | 7.888185 | 0.957538 |
| bridge_arithmetic_normalisation | 47 | 56.277362 | 2292.083 | 95.944 | 104.256 | 106.539 | 99.381 | 231.457 | 264.430 | 21132/51649 | 8.254082 | 1.086632 |
| bridge_final_justification | 36 | 37.618063 | 9310.302 | 104.301 | 99.408 | 113.370 | 100.385 | 231.531 | 264.574 | 42390/161794 | 3.818028 | 0.953093 |
| answer_end | 1 | 0.0 | 0.000 | 104.133 | 104.133 | 104.133 | 50.588 | 231.531 | 262.246 | 0/0 | 0.0 | 1.0 |

#### `dev_real_p384_memprof` (same synthetic workload with Memprof sampling)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.023879 | 39.188 | 153.143 | 154.579 | 154.579 | - | 232.484 | 261.164 | 475/669 | 1.432548 | 1.009375 |
| symbolic_simulation | 225 | 16.42061 | 36355.614 | 155.273 | 270.750 | 294.483 | - | 347.684 | 377.332 | 5627/41254 | 8.191288 | 1.7437 |
| post_simulation_finalisation | 4 | 0.705323 | 2232.753 | 285.412 | 275.533 | 285.412 | - | 368.008 | 397.035 | 5301/40110 | 7.888185 | 0.965386 |
| bridge_arithmetic_normalisation | 47 | 38.518271 | 9522.065 | 274.073 | 336.965 | 344.563 | - | 444.879 | 474.359 | 21132/51649 | 8.254082 | 1.229471 |
| bridge_final_justification | 36 | 35.265521 | 35290.031 | 348.120 | 433.794 | 446.450 | - | 645.559 | 675.184 | 42390/161794 | 3.818028 | 1.246104 |
| answer_end | 1 | 0.0 | 0.000 | 452.596 | 452.596 | 452.596 | - | 648.188 | 677.941 | 0/0 | 0.0 | 1.0 |

Memprof overhead is visible: sampling at rate 0.001 raised peak RSS from
231.531 MiB to 648.188 MiB and the allocated counter from 21.584 GiB to
84.216 GiB on the same synthetic workload; treated as instrumentation
overhead. Totals reported by the probe: `mp_samples=3,331,212`,
`mp_words=32,609,475`, with `mp_minor=3,321,021`, `mp_major=2,986`,
`mp_promote=314,267`. Top sites at the end of the run include
`Z.mul` (115,151 samples / 717,093 words), `Q.mk`, `Hol_lib.dest_numeral`,
`Stdlib.failwith`; during symbolic simulation top sites include
`Hol_lib.ONCE_DEPTH_CONV.COMB_QCONV`, `Stdlib__Hashtbl.fold`, and probe
bookkeeping. No single dominant mechanism threshold was met for that
measurement (`mixed_or_insufficient_evidence`).

## 6. Identified hotspot and mechanism

### 6.1 Classification

The target blow-up is **not** symbolic simulation and **not** a
sharing-ratio explosion. It is **one arithmetic decision-procedure call
allocating gigabytes**, classified by the ledger as
`one_arithmetic_call_allocates_gigabytes` for all three spent-row runs.

Source chain in `tools/bridge_fwd_mont.ml`:

- `fwd_close_branch_tac` → `solve_residual` (line 977) → bad-atom loop calls
  `fwd_try_force_atom !rows_acc !tbl_ref a 6` (line 994) →
  `fwd_try_force_atom` (line 686) builds `ths = eq_ths @ bnd_ths` and calls
  `prove(bridge_mk_imps ths goal, INT_ARITH_TAC)` inside `try_val`
  (lines 713–718), first for `fwd_zero` then for `fwd_one`.

Trace markers (measurement-only insertion around that exact call, from
`tools/tomont_memory_diagnosis.py` `SOLVE_TRACE_PATCHES`):

```text
bridge:solve_residual:1
bridge:solve_residual:unit_elim_entry
bridge:solve_residual:unit_elim_done
bridge:solve_residual:bad_nonempty:75
bridge:solve_residual:force_atom:entry:127
bridge:force_atom:prove:entry:46
```

(`trace_23g` tail; the `46` is `List.length ths`, the number of assumptions
passed to `INT_ARITH_TAC`.)

### 6.2 Exact trace evidence

`tomont_p384_trace_23g` (308 markers, `--trace --skip-decoded --full-gc off`):

- seq 306 `bridge:solve_residual:force_atom:entry:127` at wall 20.3121 s:
  live heap (quick) 447,773,704 B, RSS 505,856 kB, cgroup current
  549,281,792 B.
- seq 307 `bridge:force_atom:prove:entry:46` at wall 20.3153 s (first
  `try_val fwd_zero` call): live 447,773,704 B, RSS 505,856 kB, cumulative
  allocation 142,823,386,504 B.
- seq 308 `bridge:force_atom:prove:entry:46` at wall 65.0411 s (second
  `try_val fwd_one` call, after the first `prove` returned `Failure`):
  live 21,548,603,688 B, RSS 21,355,860 kB, cgroup current
  21,941,096,448 B, cumulative allocation 240,981,892,600 B.
- Between seq 307 and seq 308: **+98,158,506,096 B allocated** and
  **+21,100,829,984 B live heap** (ledger `max_alloc_jump_marker` /
  `max_live_jump_marker`), with `sharing_ratio_delta = 0.0` and no measured
  term root expansion (`tree_bytes_before/after = 0` on these trace markers).
- The first arithmetic call thus consumed ~91 GiB cumulative allocation and
  left ~20 GiB live heap retained into the next call; the second call then
  pushed the cgroup to the exact 23 GiB cap
  (24,696,061,952 B, `oom=3`, `oom_kill=3`, `rc=137`) at ~110 s.

`tomont_p384_trace_4g` (307 markers, same trace options, 4G cap):

- last marker seq 307 `bridge:force_atom:prove:entry:46` at wall 20.3631 s,
  live 436,860,480 B, RSS 509,868 kB, cumulative allocation
  142,823,386,288 B.
- After entering that `INT_ARITH_TAC` call the cgroup rose to the exact 4 GiB
  cap (4,294,967,296 B) and the process was OOM-killed (`oom=1`,
  `oom_kill=1`, `memory.events.max=3613`, inner rc=137). The first bad call
  alone is sufficient to exhaust 4 GiB.

`tomont_p384_full` (detailed, 1504 markers, 23G reserve, inner timeout):

- peak full-GC live 218,895,600 B (seq 1500); peak quick live 330,853,432 B
  (seq 1245); last marker seq 1504 `bridge:solve_residual:1` at wall
  1148.271491 s with full-GC live 218,389,320 B, quick live 221,260,816 B,
  RSS 360,240 kB.
- cgroup cap was **not** hit (`memory.events.max=0`, `oom=0`, `oom_kill=0`);
  `memory.peak_bytes=12,292,866,048`; the probe hit the 1200 s inner timeout
  (`rc=5`, inner `cap.sh` rc=124). Post-last-marker unmeasured growth in the
  1 s cgroup samples is 11,434,565,632 B, consistent with the same
  arithmetic-procedure allocation occurring after the last marker. The
  timeout is a measurement/wall-clock limit, not a mathematical failure or a
  memory levelling result.
- Term state at the last marker: 12943 unique nodes / 47458 total nodes
  (sharing ratio 3.666692), max term depth 389, unique node bytes 310,632 B
  (~0.30 MiB), tree node bytes 1,138,992 B (~1.09 MiB), max assumption term
  unique bytes 7,392 B, max theorem unique bytes 7,392 B. Across the whole
  full run the peak term unique bytes are 430,344 B (~0.42 MiB) and peak
  tree bytes 1,138,992 B (~1.09 MiB); `term_live_ratio_peak=0.002792` and
  `term_live_ratio_at_peak_live=0.001212`.
- Therefore the hundreds of MB of measured live heap and the 11.45 GiB
  cgroup peak are not explained by retained goal/assumption theorem DAGs and
  not by a sharing-ratio explosion (peak sharing ratio 5.594327 during
  normalisation, 3.666692 at final justification); the unmeasured growth is
  inside the arithmetic decision-procedure call on the 46-assumption closure.

## 7. Memory ledger deliverable summary

`tools/memory_ledger.py` consumes the aggregate measurement JSONs and emits
the deterministic ledger schema `tekmerion.mathematical-memory-ledger/v1`
(no timestamps, sorted inputs, byte-identical rebuild via `check`). It
references `research/axis-a/lifecycle-perf-receipt.json` read-only (schema
`tekmerion.lifecycle-perf-receipt/v1`, sha256
`cc916096b9394979d250e2c8c2c5a9167e374badf70751504b612565f21f7cff`,
recorded in the ledger without modifying it), mirroring the deterministic
build/validate/check pattern of `tools/lifecycle_perf_receipt.py`.

What the ledger accounts, per marker and phase:

- **Object identity/size/dependencies/provenance/creation/final-use/
  retention/reclamation:** from bounded `TEK_OBJ` object probes keyed by
  `(role, relationship index, structural term hash)` with no term text.
  For `tomont_p384`: `tracked_object_count=730`,
  `retained_at_end_count=0`, `reclaimed_before_end_count=730`. Largest
  tracked objects include `assumption:128:1db30205` (created seq 349 at
  `bridge:decoded:norm_assum`, last seen seq 1500, peak unique bytes 27,024,
  peak tree bytes 53,280, peak depth 333, peak dependency edges 2,186) and
  `goal:-1:1b29e41c` (created seq 217, last seen seq 1500, peak unique
  bytes 22,512, peak depth 389, dependency edges 1,068). For `dev_real_p384`:
  `1039` tracked, `0` retained, `1039` reclaimed.
- **Unique vs total nodes / bytes with and without sharing:** per-marker
  `unique_nodes`, `total_nodes`, `unique_node_bytes` (sharing-aware),
  `tree_node_bytes` (tree, no sharing), `sharing_ratio`,
  `byte_sharing_ratio`, savings, max depth, goal/assumption/hypothesis/
  theorem sizes. Peak sharing is modest (5.594 max in target normalisation;
  3.667 final justification; 3.817 on the synthetic workload); no sharing
  explosion.
- **Amplification and memory per relationship:** for `tomont_p384`,
  `allocation_to_peak_unique_ratio=306.820092`,
  `allocation_to_peak_term_unique_bytes_ratio=156064.841466`,
  `peak_live_to_startup_live_ratio=1.239798`, peak term unique bytes 430,344 B,
  peak tree bytes 1,138,992 B, max assumption-term unique bytes 24,648 B, max
  theorem unique bytes 27,024 B. Memory per relationship is reported in
  `memory_per_relationship` (peak relationship marker at seq 1501
  `bridge:entry`, `live_bytes=224,352,888` with live per relationship /
  per assumption fields). For `tomont_p384_trace_23g`, the seq 307→308
  boundary has `representation_amplification=48.12387` with
  `alloc_delta_bytes=98,158,506,096`. Top live-amplification boundaries are
  recorded per workload.
- **Bytes allocated/retained/released and peak live state:**
  `bytes_accounting` records `allocated_in_run_bytes`,
  `retained_growth_bytes_sum`, `released_bytes_sum`,
  `peak_live_bytes_quick`, `peak_live_bytes_full_gc`, `peak_rss_kb`,
  `peak_pss_kb`, `peak_vmsize_kb`, `peak_cgroup_bytes`,
  `post_last_marker_unmeasured_growth_bytes`, and term-live ratios. For
  `tomont_p384`: allocated in run 67,161,568,136 B; retained growth sum
  762,451,088 B; released sum 717,747,776 B; peak live full-GC 218,895,600 B;
  peak RSS 360,240 kB; peak PSS 357,425 kB; peak cgroup 12,292,866,048 B;
  post-last-marker growth 11,434,565,632 B.
- **Hotspot classifier:** distinguishes
  `smooth_live_growth_from_retained_state`,
  `sharing_ratio_explosion_at_rewrite`, and
  `one_arithmetic_call_allocates_gigabytes` (including growth after the
  last marker visible in 1 s cgroup samples); all three mechanisms are
  covered by tests.
- **Matched-workload baselines and scaling hooks:** `scaling_hooks` groups
  by `(task, arch, op, limb_width, instruction_count)` and records
  per-instruction/per-limb/per-relationship metrics. In this Stage-0 set the
  two workload groups (`tomont_p384` 201 instructions vs `real_p384` 224
  instructions) are explicitly `comparable=false`,
  `matched_instrumentation=false` (different caps/full-GC/trace/memprof
  options), so no cross-workload regression claim is made. Scaling hooks are
  present for future matched runs.
- **Independently adjudicated regression gates:** schema
  `tekmerion.memory-regression-gate/v1`; 25 baseline gates recorded
  (`gate_count=25`, `adjudicated_runs=0`) with thresholds such as
  `candidate <= 1.10 * baseline` and `sharing_ratio >= 0.90 * baseline`
  requiring matched workloads. `gate`/`adjudicate` recompute from raw
  measurements rather than trusting a stored ledger; tests cover tamper
  rejection, gate adjudication, and not-comparable refusal.

## 8. Rust allocation/representation amplification and Rust→OCaml boundary

- Emitter: `/mnt/1tb_kingston/Tekmerion/target/release/emit`, sha256
  `70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f`.
- Disposable phase generation (recorded in `phase_answer`):
  wall `0.029783010482788086` s, child peak RSS `113,272` kB,
  output 430,608 bytes, sha256
  `0a9689d0e8922bdefca4fc9bd3c2e12e87fe48aa60a724f9f3c6655442954538`.
- Pinned answer: 428,057 bytes, sha256
  `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`
  (`text_read=false`); phase-minus-pinned size difference 2,551 bytes.
- Input sizes: object 1,952 bytes; query 639 bytes (from `stat -c %s` above).
- **Exact blocker:** no Rust allocation profiler (`dhat`, `heaptrack`,
  `perf`) is installed on this host; `command -v` reports all three absent
  (`valgrind` is present at `/home/one/.local/bin/valgrind` but was not
  used for Rust allocation profiling). Therefore Rust-side allocation
  attribution (representation amplification inside the emitter, allocation
  sites, peak heap) is not measured; only emitter wall time, wait4 child peak
  RSS, and emitted byte counts are available. The emitter finishes in ~0.03 s
  with ~111 MiB RSS, while the spent-row blow-up occurs in the OCaml/HOL
  Light proof process (~20 GiB live heap after one arithmetic call), so the
  measured hotspot is on the OCaml proof side, not the Rust emitter. The
  Rust→OCaml boundary is captured by the emitted answer/phase-answer sizes
  and hashes above; no answer text was inspected to map proof steps.

## 9. Citations and verified sources

- **OCaml 5.4 `Gc` module documentation**
  (`https://ocaml.org/manual/5.4/api/Gc.html`, fetched 2026-12-19):
  `Gc.stat` triggers a full major collection and reports accurate live
  words/blocks; `Gc.quick_stat` returns cheaper sampled statistics without
  forcing a full major collection, with live counters updated at the
  last collection; `Gc.Memprof` samples allocated words with callbacks
  (minor/major/promoted); `Gc.counters` returns minor/promoted/major word
  counters. The probe uses `Gc.stat` for explicit full-GC live heap
  (`gc_full_live_bytes`), `Gc.quick_stat` for the per-marker fields
  (`gc_live_bytes` etc.), `Gc.Memprof` for sampled allocation sites in the
  Memprof run, and GC word/collection counters. Note that the OCaml API does
  not expose cumulative GC time; the ledger records GC counts/words, process
  CPU time, and explicit full-GC timing instead.
- **Linux kernel cgroup v2 documentation**
  (`https://docs.kernel.org/admin-guide/cgroup-v2.html`, fetched 2026-12-19):
  `memory.current` reports memory charged to the cgroup and its descendants;
  `memory.max` sets the hard limit and invokes the in-cgroup OOM killer when
  reached; `memory.swap.max=0` prevents swap escape; `memory.events`
  exposes `max`, `oom`, `oom_kill` counters, and the peak is tracked. The
  runs used the verified cgroup v2 memory controller with `memory.max`,
  `memory.swap.max=0`, and read `memory.peak`/`memory.events`; the cgroup
  `memory.current` includes page cache charged to the cgroup and is not
  identical to process RSS.
- **Local HOL Light sources** (verified in this repository, not external
  claims):
  - `.bench/hol-light-stamp3/fusion.ml`: `type term = Var of string *
    hol_type | Const of string * hol_type | Comb of term * term | Abs of
    term * term` at lines 107–110; primitive constructors `mk_var` (464),
    `mk_const` (466), `mk_abs` (471), `mk_comb` (476) build fresh values
    (no hash-consing), and destructors `dest_var` (486), `dest_const` (489),
    `dest_comb` (492), `dest_abs` (495). This supports the probe's structural
    term traversal and block-size accounting.
  - `.bench/hol-light-stamp3/simp.ml`: `REWRITE_CONV` at line 431,
    `REWRITE_RULE` at line 448, `REWRITE_TAC` at line 470. These are the
    rewrite entry points whose per-marker representation/sharing behaviour
    the probe measures.

## 10. Evidence-based remediation plan

1. **Primary fix — replace the giant `INT_ARITH_TAC` call in the bridge
   final justification.** In `tools/bridge_fwd_mont.ml`,
   `fwd_try_force_atom` (and the analogous `fwd_try_force_bound`) calls
   `prove(bridge_mk_imps ths goal, INT_ARITH_TAC)` on the entire closure
   `ths` (46 assumptions at the observed trigger; 127 rows at the bad-atom
   step). This single call allocates ~98 GB cumulatively and retains ~21 GB
   live heap on the 46-assumption closure, and the following `try_val` call
   reaches the 4 GiB and 23 GiB caps in the trace runs. Replace it with a
   bounded, explicit linear-combination certificate over only the relevant
   bounds/equalities (reusing the existing `fwd_solve_linear` /
   `fwd_combine_theorems` construction pattern or a minimal
   `bridge_mk_imps` proof of the single-atom equality/inequality using a
   small explicit arithmetic step). The final theorem must still be proved
   and kernel-checked; no oracle or unchecked shortcut.
2. **Minimize and guard the closure.** The observed trigger is a 46-assumption
   closure passed to general `INT_ARITH_TAC`; add a structural guard that
   refuses general `INT_ARITH_TAC` above a small assumption/row threshold and
   routes to the explicit certificate path instead. Keep the fix generic
   (structural; no task/modulus/atom-name special cases) so it does not
   overfit `tomont_p384`.
3. **Revalidate after any emitted-answer change.** A bridge change will change
   emitted answers; per repository rules, refreeze/re-emit/recheck the census
   under the relevant task (T11.123.9) rather than reusing the old pinned
   answer. This Stage-0 diagnosis makes no sealed/coverage/retry claim and
   changes neither the pinned answer nor sealed evidence.
4. **Secondary, lower priority — decoded normalisation.** The detailed run
   shows the bridge arithmetic-normalisation phase has 1287 markers and many
   repeated goal-context operations across 128 branches, but measured term
   DAGs stay around 0.3–1.1 MiB and live heap stays ~77–360 MiB; it is not
   the blow-up. Any normalisation optimisation should be measured after the
   primary arithmetic fix, using `--skip-decoded`/sparse markers so probe
   overhead does not mask solver time.
5. **Diagnostics discipline.** For future timing runs use `--full-gc off` or
   sparse `--full-gc auto` markers; do not run full-GC + term-graph analysis
   at every decoded marker when wall time matters. Record memory shape and
   wall time separately.
6. **Regression gates.** For future matched runs use
   `python3 tools/memory_ledger.py gate --baseline-measurement A
   --candidate-measurement B --out-json gate.json` with matched
   instrumentation (same cap, full-GC, trace, memprof, marker stride);
   baseline gates in the committed ledger are records only, not claims. Add
   wider matched populations to populate scaling baselines.

## 11. Focused test outputs (verbatim)

```text
$ python3 -m py_compile tools/memory_ledger.py tools/tomont_memory_diagnosis.py; echo "py_compile_rc=$?"; python3 -m unittest tests.test_memory_ledger -v; echo "unittest_rc=$?"
py_compile_rc=0
test_adjudicate_rejects_tampered_ledger (tests.test_memory_ledger.MemoryLedgerTest.test_adjudicate_rejects_tampered_ledger) ... ok
test_build_is_deterministic_and_accounts_objects_and_phases (tests.test_memory_ledger.MemoryLedgerTest.test_build_is_deterministic_and_accounts_objects_and_phases) ... ok
test_committed_ledger_if_present_is_fresh_and_valid (tests.test_memory_ledger.MemoryLedgerTest.test_committed_ledger_if_present_is_fresh_and_valid) ... ok
test_decision_0028_scope_and_authorization (tests.test_memory_ledger.MemoryLedgerTest.test_decision_0028_scope_and_authorization) ... ok
test_hotspot_classification_mechanisms (tests.test_memory_ledger.MemoryLedgerTest.test_hotspot_classification_mechanisms) ... ok
test_ledger_integration_references_existing_lifecycle_receipt (tests.test_memory_ledger.MemoryLedgerTest.test_ledger_integration_references_existing_lifecycle_receipt) ... ok
test_parse_objects_and_rss_summary (tests.test_memory_ledger.MemoryLedgerTest.test_parse_objects_and_rss_summary) ... ok
test_probe_patch_is_measurement_only_and_handles_all_anchors (tests.test_memory_ledger.MemoryLedgerTest.test_probe_patch_is_measurement_only_and_handles_all_anchors) ... ok
test_probe_source_has_required_accounting_fields (tests.test_memory_ledger.MemoryLedgerTest.test_probe_source_has_required_accounting_fields) ... ok
test_proof_consultations_log_stays_empty (tests.test_memory_ledger.MemoryLedgerTest.test_proof_consultations_log_stays_empty) ... ok
test_regression_gate_and_gate_adjudication (tests.test_memory_ledger.MemoryLedgerTest.test_regression_gate_and_gate_adjudication) ... ok

----------------------------------------------------------------------
Ran 11 tests in 0.846s

OK
unittest_rc=0
```

```text
$ python3 -m unittest tests.test_mem_policy tests.test_cap_rss -v 2>&1; echo "cap_tests_rc=$?"
test_exclusive_host_all_gates_satisfied_allows (tests.test_mem_policy.ExclusiveHostTests.test_exclusive_host_all_gates_satisfied_allows) ... ok
test_exclusive_rejects_heavy_competitor_unless_baseline_declared (tests.test_mem_policy.ExclusiveHostTests.test_exclusive_rejects_heavy_competitor_unless_baseline_declared) ... ok
test_exclusive_requires_available_at_least_cap_plus_margin (tests.test_mem_policy.ExclusiveHostTests.test_exclusive_requires_available_at_least_cap_plus_margin) ... ok
test_exclusive_requires_explicit_intent (tests.test_mem_policy.ExclusiveHostTests.test_exclusive_requires_explicit_intent) ... ok
test_exclusive_requires_lock_held (tests.test_mem_policy.ExclusiveHostTests.test_exclusive_requires_lock_held) ... ok
test_exclusive_requires_swap_off (tests.test_mem_policy.ExclusiveHostTests.test_exclusive_requires_swap_off) ... ok
test_cgroup_v2_controller_and_current_fail_closed (tests.test_mem_policy.ReservePolicyTests.test_cgroup_v2_controller_and_current_fail_closed) ... ok
test_explicit_reserve_calculation_and_max_safe_cap (tests.test_mem_policy.ReservePolicyTests.test_explicit_reserve_calculation_and_max_safe_cap) ... ok
test_explicit_reserve_changes_threshold (tests.test_mem_policy.ReservePolicyTests.test_explicit_reserve_changes_threshold) ... ok
test_fail_closed_on_pressure_and_containment (tests.test_mem_policy.ReservePolicyTests.test_fail_closed_on_pressure_and_containment) ... ok
test_refuses_when_available_below_cap_plus_reserve (tests.test_mem_policy.ReservePolicyTests.test_refuses_when_available_below_cap_plus_reserve) ... ok
test_cap_exclusive_host_requires_intent_and_no_competitor (tests.test_mem_policy.WrapperIntegrationTests.test_cap_exclusive_host_requires_intent_and_no_competitor) ... ok
test_cap_reserve_cgroup_only_runs_without_rlimit_as (tests.test_mem_policy.WrapperIntegrationTests.test_cap_reserve_cgroup_only_runs_without_rlimit_as) ... ok
test_cap_reserve_refuses_below_cap_plus_reserve (tests.test_mem_policy.WrapperIntegrationTests.test_cap_reserve_refuses_below_cap_plus_reserve) ... ok
test_cap_reserve_refuses_without_cgroup_containment (tests.test_mem_policy.WrapperIntegrationTests.test_cap_reserve_refuses_without_cgroup_containment) ... ok
test_cap_rss_forwards_reserve_exclusive_flags_fail_closed (tests.test_mem_policy.WrapperIntegrationTests.test_cap_rss_forwards_reserve_exclusive_flags_fail_closed) ... ok
test_decision_0026_200g_limit_and_refusals_unchanged (tests.test_mem_policy.WrapperIntegrationTests.test_decision_0026_200g_limit_and_refusals_unchanged) ... ok
test_mem_guard_exclusive_mode_uses_same_gates (tests.test_mem_policy.WrapperIntegrationTests.test_mem_guard_exclusive_mode_uses_same_gates) ... ok
test_mem_guard_reserve_mode_uses_explicit_reserve (tests.test_mem_policy.WrapperIntegrationTests.test_mem_guard_reserve_mode_uses_explicit_reserve) ... ok
test_nested_cap_sh_under_cgroup_only_contract_has_no_rlimit_as (tests.test_mem_policy.WrapperIntegrationTests.test_nested_cap_sh_under_cgroup_only_contract_has_no_rlimit_as) ... ok
test_allocation_over_cap_is_oom_killed (tests.test_cap_rss.CapRssTests.test_allocation_over_cap_is_oom_killed) ... ok
test_arguments_and_exit_status_passthrough (tests.test_cap_rss.CapRssTests.test_arguments_and_exit_status_passthrough) ... ok
test_at_most_one_heavy_session (tests.test_cap_rss.CapRssTests.test_at_most_one_heavy_session) ... ok
test_decision_0026_authorizes_200g_cgroup_only (tests.test_cap_rss.CapRssTests.test_decision_0026_authorizes_200g_cgroup_only) ... ok
test_decision_authorizes_17g_up_to_28g (tests.test_cap_rss.CapRssTests.test_decision_authorizes_17g_up_to_28g) ... ok
test_decision_validation_fail_closed (tests.test_cap_rss.CapRssTests.test_decision_validation_fail_closed) ... ok
test_default_cap_is_6g (tests.test_cap_rss.CapRssTests.test_default_cap_is_6g) ... ok
test_invalid_limit_or_missing_command_refused (tests.test_cap_rss.CapRssTests.test_invalid_limit_or_missing_command_refused) ... ok
test_legacy_as_cap_is_not_applied_as_rlimit_as (tests.test_cap_rss.CapRssTests.test_legacy_as_cap_is_not_applied_as_rlimit_as) ... ok
test_nested_cap_sh_under_cap_rss_has_no_rlimit_as (tests.test_cap_rss.CapRssTests.test_nested_cap_sh_under_cap_rss_has_no_rlimit_as) ... ok
test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom (tests.test_cap_rss.CapRssTests.test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom) ... ok
test_normal_cap_sh_ignores_invalid_inherited_contract (tests.test_cap_rss.CapRssTests.test_normal_cap_sh_ignores_invalid_inherited_contract) ... ok
test_normal_cap_sh_still_applies_rlimit_as (tests.test_cap_rss.CapRssTests.test_normal_cap_sh_still_applies_rlimit_as) ... ok
test_refuses_above_16g_without_decision_and_above_28g_always (tests.test_cap_rss.CapRssTests.test_refuses_above_16g_without_decision_and_above_28g_always) ... ok
test_refuses_limit_above_16g (tests.test_cap_rss.CapRssTests.test_refuses_limit_above_16g) ... ok
test_rss_log_samples_once_per_second_and_reports_peak (tests.test_cap_rss.CapRssTests.test_rss_log_samples_once_per_second_and_reports_peak) ... ok
test_rss_log_unwritable_refuses_before_command (tests.test_cap_rss.CapRssTests.test_rss_log_unwritable_refuses_before_command) ... ok
test_small_allocation_succeeds_under_128m (tests.test_cap_rss.CapRssTests.test_small_allocation_succeeds_under_128m) ... ok
test_standalone_cap_rss_keeps_3x_preflight_fail_closed (tests.test_cap_rss.CapRssTests.test_standalone_cap_rss_keeps_3x_preflight_fail_closed) ... ok
test_unavailable_enforcement_refuses_without_running (tests.test_cap_rss.CapRssTests.test_unavailable_enforcement_refuses_without_running) ... ok

----------------------------------------------------------------------
Ran 40 tests in 6.398s

OK
cap_tests_rc=0
```

## 12. File sizes, hashes, and safety verification

```text
$ stat -c '%s %n' research/receipts/t11_123_1-measurements/*.json research/axis-a/mathematical-memory-ledger.json
1428623 research/receipts/t11_123_1-measurements/dev_real_p384.json
1054784 research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json
7262009 research/receipts/t11_123_1-measurements/tomont_p384_full.json
830205 research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json
827331 research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json
7911294 research/axis-a/mathematical-memory-ledger.json
```

All five measurement files and the ledger JSON are below the hard 8 MiB
(8,388,608 B) limit. The 1 s RSS logs under
`research/receipts/t11_123_1-rss/` are 9,364–165,353 bytes each.

```text
$ sha256sum ... (recorded hashes)
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t1111185/emission/answer.txt
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t111119/emission-repin/answer.txt
2d2c3ae3fdf9062ce741215907524c19733f5a96091a276e56d27dfcd06e336d  research/receipts/t11_123_1-measurements/dev_real_p384.json
543efc06a7355ff235e24c9c61d01c2bb552a02e155ff08a49cc32fe2604aed4  research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json
5d1ddbf46f7eab542c8ad328574f6b19e555dd4e77718f270ed20597ae65269b  research/receipts/t11_123_1-measurements/tomont_p384_full.json
10d29abaf846d4c47a49af66035273c552f72ad0157ec959753c97fe5ad00531  research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json
a1afaa3d1877d5f79da2cf3d44184c9ca74c2ad6df642afd4898e1e630a063c5  research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json
62d608c84d5877eb54f8d0a73093097153dd0ea18a1c9598ed89ad4be34613fd  research/receipts/t11_123_1-spent-dev-manifest.json
1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82  research/axis-a/mathematical-memory-ledger.json
e97e413f811e54443219e85a4b9b890561df7c661a71cca3b2ad25b48972246c  tools/memory_ledger.py
631b38ab98d45816a1db9fd579e93ee6504d4d0de62262ad4cb0d2fe094ea0de  tools/tomont_memory_diagnosis.py
606d4223a61283fe6f693f0f19c3fe3631e4307f9715fdd9d93587d76f86faa5  tools/tomont_memory_probe.ml
470f80d5ba816b5b2a06066d6d6f683b8ebec8cec9ee0db87765da63dbee689c  tests/test_memory_ledger.py
df27d0c155fafe6973a31f23019839cd37be46d0158ba47d4163ee65f370ec0b  research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md
```

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl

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
  "roots": [ ... ".bench/s2n-bignum/arm/proofs", ".bench/s2n-bignum/x86/proofs", ".bench/ml_files", all "locked": true ... ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json",
  "state_manifest_used_for_locked": false
}

$ git status --short
?? research/axis-a/mathematical-memory-ledger.json
?? research/axis-a/mathematical-memory-ledger.md
?? research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md
?? research/receipts/t11_123_1-measurements/
?? research/receipts/t11_123_1-rss/
?? research/receipts/t11_123_1-spent-dev-manifest.json
?? tests/test_memory_ledger.py
?? tools/memory_ledger.py
?? tools/tomont_memory_diagnosis.py
?? tools/tomont_memory_probe.ml
```

`git diff --stat` and `git diff --cached --stat` are empty; no tracked file
was modified. Publication is deferred to the orchestrator. `TODO.md` was not
edited. No frozen engine, pinned answer, sealed evidence, proof tree, or
historical receipt was modified. `.bench/` artifacts remain gitignored and
outside the tracked tree.

## 13. Suggested `TODO.md` update (for the orchestrator; not applied here)

- **T11.123.1** — done: per-marker/per-tactic instrumentation and capped
  measurements under decision 0028; receipts
  `research/receipts/t11_123_1-tomont-memory-diagnosis.md`,
  `research/receipts/t11_123_1-measurements/`,
  `research/receipts/t11_123_1-rss/`,
  `research/receipts/t11_123_1-spent-dev-manifest.json`. Hotspot:
  `fwd_try_force_atom` → `prove(bridge_mk_imps ths goal, INT_ARITH_TAC)` on
  46 assumptions (`bridge:force_atom:prove:entry:46`); one arithmetic call
  allocates ~98 GB and leaves ~21.5 GB live; 4G and 23G trace runs OOM-killed
  at cap; detailed 23G run timed out with cap not hit.
- **T11.123.2** — done: deterministic mathematical memory ledger
  `tools/memory_ledger.py`, tests `tests/test_memory_ledger.py` (11 tests
  OK), generated `research/axis-a/mathematical-memory-ledger.json` /
  `.md` (7,911,294 B / 40,643 B; validate/adjudicate/check OK), read-only
  integration with `research/axis-a/lifecycle-perf-receipt.json`.
- **T11.122.2** — done: per-phase diagnosis and ledger phases
  (`setup_rewrite`, `symbolic_simulation`,
  `post_simulation_finalisation`, `bridge_arithmetic_normalisation`,
  `bridge_final_justification`); phase table in ledger/receipt; decoded
  normalisation is not the blow-up.
- **T11.121.3** — done: 22.82 GiB blow-up diagnosed as a single
  `INT_ARITH_TAC` call in the bridge final justification, not symbolic
  simulation and not sharing-ratio explosion; remediation plan in receipt
  Section 10 (bounded explicit linear-combination certificate, closure
  threshold guard, generic fix; re-emit/recheck under T11.123.9).
- Do **not** mark the sealed attempt-2 re-execution or any retry/reserve
  spend done: this work is development-diagnostic only under decision 0028.

## 14. Post-publication ledger freshness correction

The ledger's `lifecycle_perf_receipt` input hash was refreshed after the
derived lifecycle report changed. Measurements are unchanged; the current
`research/axis-a/mathematical-memory-ledger.json` SHA-256 is
`fbe3d7c85675627dc122a37317d9a0a5374577100018fce9b9a6681be100e5a0`
(7,911,294 bytes). The earlier hash
`1c9beeecb78ee5595d1acb95b546eb3b4c61b7dec05897567f6649ed00e42b82` in
Section 4 and command transcripts is superseded by this correction; the
forensic measurement evidence is unchanged.
