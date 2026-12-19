# XCII.776 — Memory accounting policy, exclusive-host audit, and T11.122.1 receipt

- **Task:** T11.122.1 (primary) and T11.122.6 overlap (existing-host budget, no
  hardware procurement dependency)
- **Date:** 2026-12-19
- **Decision:** `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
- **Host:** `Linux 7.3.9-2-cachyos x86_64 GNU/Linux`
- **Constraints observed:** read-only inspection; no process killed/restarted;
  no cgroup changes; no heavy proof/build; no frozen/answer/proof paths read;
  no commit/push performed.
- All command outputs below are actual outputs captured on this host. Values
  such as `MemAvailable` vary between snapshots because the host is live; each
  snapshot is labelled by its command.

## 1. Host memory audit

### 1.1 `free -b`

```text
$ free -b
               total        used        free      shared  buff/cache   available
Mem:     134721679360 45082595328 51387588608  1199214592 36287361024 89639084032
Swap:    134721040384     2932736 134718107648
```

### 1.2 `/proc/meminfo` (full snapshot)

```text
$ cat /proc/meminfo
MemTotal:       131564140 kB
MemFree:        50023672 kB
MemAvailable:   87463444 kB
Buffers:         3761272 kB
Cached:         26212264 kB
SwapCached:            4 kB
Active:         46161560 kB
Inactive:       26885796 kB
Active(anon):   35236644 kB
Inactive(anon):  4700144 kB
Active(file):   10924916 kB
Inactive(file): 22185652 kB
Unevictable:        1040 kB
Mlocked:            1036 kB
SwapTotal:      131563516 kB
SwapFree:       131560668 kB
Zswap:                 0 kB
Zswapped:              0 kB
Dirty:             14232 kB
Writeback:             0 kB
AnonPages:      42878912 kB
Mapped:          3208228 kB
Shmem:           1172896 kB
KReclaimable:    5579988 kB
Slab:            6041272 kB
SReclaimable:    5469852 kB
SUnreclaim:       571420 kB
KernelStack:       46352 kB
PageTables:       270260 kB
SecPageTables:      6196 kB
NFS_Unstable:          0 kB
Bounce:                0 kB
WritebackTmp:          0 kB
CommitLimit:    197345584 kB
Committed_AS:   79135016 kB
VmallocTotal:   34359738367 kB
VmallocUsed:      681904 kB
VmallocChunk:          0 kB
Percpu:            24320 kB
HardwareCorrupted:     0 kB
AnonHugePages:   6545408 kB
ShmemHugePages:        0 kB
ShmemPmdMapped:        0 kB
FileHugePages:   1079296 kB
FilePmdMapped:    821248 kB
CmaTotal:              0 kB
CmaFree:               0 kB
Unaccepted:            0 kB
Balloon:               0 kB
GPUActive:             0 kB
GPUReclaim:            0 kB
HugePages_Total:       0
HugePages_Free:        0
HugePages_Rsvd:        0
HugePages_Surp:        0
Hugepagesize:       2048 kB
Hugetlb:               0 kB
DirectMap4k:     2980724 kB
DirectMap2M:    85815296 kB
DirectMap1G:    45088768 kB
```

Selected fields captured in the concurrent audit batch:

```text
$ grep -E '^(MemTotal|MemFree|MemAvailable|Buffers|Cached|SReclaimable|Shmem|SwapTotal|SwapFree|CommitLimit|Committed_AS):' /proc/meminfo
MemTotal:       131564140 kB
MemFree:        50183192 kB
MemAvailable:   87538168 kB
Buffers:         3760488 kB
Cached:         26206580 kB
SwapTotal:      131563516 kB
SwapFree:       131560652 kB
Shmem:           1171108 kB
SReclaimable:    5469808 kB
CommitLimit:    197345584 kB
Committed_AS:   112594632 kB
```

### 1.3 Swap and pressure

```text
$ swapon --show --bytes
NAME       TYPE              SIZE    USED PRIO
/dev/zram0 partition 134721040384 2932736  100

$ cat /proc/swaps
Filename				Type		Size		Used		Priority
/dev/zram0                              partition	131563516	2864		100

$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=475698
full avg10=0.00 avg60=0.00 avg300=0.00 total=471102
```

Host swap is active (`/dev/zram0`), so exclusive-host swap-off gate is **not
met**. It was not disabled (outside this task's no-change scope).

### 1.4 Cgroup v2 version, mount, controllers, and aggregate accounting

```text
$ uname -srmo
Linux 7.3.9-2-cachyos x86_64 GNU/Linux

$ cat /proc/self/cgroup
1:net_cls:/
0::/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service

$ grep cgroup /proc/mounts
cgroup2 /sys/fs/cgroup cgroup2 rw,nosuid,nodev,noexec,relatime,nsdelegate,memory_recursiveprot,memory_hugetlb_accounting 0 0
net_cls /sys/fs/cgroup/net_cls cgroup rw,relatime,net_cls 0 0

$ cat /sys/fs/cgroup/cgroup.controllers
cpuset cpu io memory hugetlb pids rdma misc dmem

$ cat /sys/fs/cgroup/cgroup.subtree_control
cpuset cpu io memory pids

$ CGDIR=$(awk -F: '$1=="0"{print "/sys/fs/cgroup"$3; exit}' /proc/self/cgroup); echo "$CGDIR"
/sys/fs/cgroup/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service

memory.current = 31648735232
memory.max = max
memory.high = max
memory.swap.current = 0
memory.swap.max = max
memory.events:
  low 0
  high 0
  max 0
  oom 0
  oom_kill 0
  oom_group_kill 0
  sock_throttled 0
memory.pressure:
  some avg10=0.00 avg60=0.00 avg300=0.00 total=20
  full avg10=0.00 avg60=0.00 avg300=0.00 total=6
memory.stat selected:
  anon 22092742656
  file 8861581312
  kernel 603893760
  shmem 191131648
  slab_reclaimable 459780072
  slab_unreclaimable 2622640
```

Note: the current user's cgroup already accounts ~31.65 GB aggregate
(`memory.current` = anon + file + kernel etc.), while `memory.max=max`. cgroup
v2 is mounted; the memory controller is available; the memory controller is
enabled in `cgroup.subtree_control`.

### 1.5 Top processes by RSS and PSS (PIDs, no kills)

```text
$ python3 - <<'PY'
# read /proc/<pid>/status VmRSS and /proc/<pid>/smaps_rollup Pss; sort by RSS
...
PY
TOP PROCESSES BY RSS (rss_kb pss_kb pid comm):
  21636848   21427573  921699 desktop-editor
   3493836    3408186    5762 kate
   2640644    2037876    4011 firefox
   1842600    1683563    4358 WebExtensions
   1179764     992965    5228 Isolated Web Co
   1042192     737832    1961 plasmashell
    894608     700275    5146 Isolated Web Co
    854808     682500    5151 Isolated Web Co
    833008     609824  497754 Isolated Web Co
    784844     575235  946356 Isolated Web Co
    778244     549690  596907 Isolated Web Co
    762656     555191  923009 Isolated Web Co
    734232     558994    4939 Isolated Web Co
    726392     556575   19672 Isolated Web Co
    697672     520472   63950 Isolated Web Co
GROUP zed/agent ancestor tree: n=2 rss_kb=21676732 pss_kb=21449285
GROUP kate: n=1 rss_kb=3493836 pss_kb=3408186
GROUP firefox family: n=33 rss_kb=21019004 pss_kb=14427640
GROUP plasma/kwin/desktop: n=6 rss_kb=2821904 pss_kb=1896567
GROUP chrome: n=17 rss_kb=4065260 pss_kb=1848414
TOTAL processes: n=521 rss_kb=60107792 pss_kb=46652600
HEAVY >=1048576 kB PSS (rss_kb pss_kb pid comm):
  21636848   21427573  921699 desktop-editor
   3493836    3408186    5762 kate
   2640644    2037876    4011 firefox
   1842600    1683563    4358 WebExtensions
```

Process ancestry and closability:

```text
self pid 951335 ppid 951330
ancestor 951335 python3 ppid 951330 python3 -
ancestor 951330 sh ppid 921699 /bin/sh -i -c exec </dev/null
ancestor 921699 desktop-editor ppid 1811 /home/one/.local/editor.app/libexec/desktop-editor editor-cli:///tmp/editor.sock
ancestor 1811 systemd ppid 1 /usr/lib/systemd/systemd --user
```

The ~20.4 GiB PSS holder is **active `desktop-editor` PID 921699**, the ancestor
of the agent shell and audit processes; it is not closable or shareable safely
without killing the active editor/agent session. `kate` PID 5762 (~3.25 GiB
PSS) and the Firefox family (~13.76 GiB total PSS; largest process PID 4011
~1.94 GiB PSS, WebExtensions PID 4358 ~1.61 GiB PSS) are also interactive
baseline processes. None was killed/restarted.

### 1.6 Heavy-session lock state

```text
$ ls -l .bench/.heavy.lock
-rw-r--r-- 1 one one 0 Dec 17 01:29 .bench/.heavy.lock
$ flock -n .bench/.heavy.lock true; echo "flock_probe_rc=$?"
flock_probe_rc=0
```

The lock is **free** in the idle audit state (`flock_probe_rc=0` means a
non-blocking lock succeeded and was immediately released). During an actual
`tools/cap.sh` launch, cap.sh acquires it before the policy helper probes it;
the helper treats busy flock as held. Standalone exclusive audit reports
`lock_not_held` because no launch is in progress.

## 2. Helper audit (real host, read-only)

```text
$ python3 tools/mem_policy.py audit --policy reserve --cap-kb 1048576 \
    --reserve-kb 8388608 --cgroup-only
mem_policy: policy=reserve exclusive_host=0 cap_bytes=1073741824 cap_kb=1048576 available_bytes=89555439616 available_kib=87456484 available_gib=83.405 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=9663676416 required_available_kb=9437184 max_safe_cap_bytes=80965505024 max_safe_cap_gb=75 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service cgroup_current_bytes=31619485696 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none
audit_reserve_rc=0

$ python3 tools/mem_policy.py audit --policy reserve --cap-kb 1048576 \
    --reserve-kb 8388608 --cgroup-only --exclusive-host \
    --exclusive-intent T11.122.1-host-audit
mem_policy: policy=reserve exclusive_host=1 cap_bytes=1073741824 cap_kb=1048576 available_bytes=89585586176 available_kib=87485924 available_gib=83.433 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=9663676416 required_available_kb=9437184 max_safe_cap_bytes=80995651584 max_safe_cap_gb=75 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service cgroup_current_bytes=31580336128 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=free lock_detail=flock_free heavy_threshold_bytes=1073741824 heavy_competitors=4 heavy_pids=921699:desktop-editor:21427973,5762:kate:3408182,4011:firefox:2038841,4358:WebExtensions:1684090 baseline_pids=none exclusive_intent=T11.122.1-host-audit verdict=refuse reason=swap_on blockers=swap_on,lock_not_held,heavy_competitors
audit_exclusive_rc=0
```

## 3. Measured available/reserve and maximum safe cap

```text
$ python3 - <<'PY'
import re
mem=open('/proc/meminfo').read()
avail_kb=int(re.search(r'^MemAvailable:\s+(\d+)',mem,re.M).group(1))
total_kb=int(re.search(r'^MemTotal:\s+(\d+)',mem,re.M).group(1))
G=1024*1024
print(f"MemTotal_kB={total_kb} MemTotal_GiB={total_kb/G:.3f}")
print(f"MemAvailable_kB={avail_kb} MemAvailable_GiB={avail_kb/G:.3f}")
for r in (4,8,12,16):
    max_kb=avail_kb-r*G
    print(f"reserve={r}GiB max_safe_cap_kB={max_kb} max_safe_cap_GiB={max_kb/G:.3f} floor_GiB={max_kb//G}")
print("100GiB_plus_8GiB_required_GiB=108")
PY
MemTotal_kB=131564140 MemTotal_GiB=125.469
MemAvailable_kB=87547176 MemAvailable_GiB=83.491
reserve=4GiB max_safe_cap_kB=83352872 max_safe_cap_GiB=79.491 floor_GiB=79
reserve=8GiB max_safe_cap_kB=79158568 max_safe_cap_GiB=75.491 floor_GiB=75
reserve=12GiB max_safe_cap_kB=74964264 max_safe_cap_GiB=71.491 floor_GiB=71
reserve=16GiB max_safe_cap_kB=70769960 max_safe_cap_GiB=67.491 floor_GiB=67
100GiB_plus_8GiB_required_GiB=108
```

Measured result at this snapshot:

- `MemAvailable` ≈ 83.4–83.5 GiB (87,463,444–87,547,176 kB in the audited
  snapshots; 89,639,084,032 bytes in the `free -b` snapshot).
- Default explicit host reserve: **8 GiB**.
- **Maximum safe execution cap (reserve policy, 8 GiB reserve): 75 GiB**
  (floor of 83.491 - 8 = 75.491).
- **100 GiB is not safely available:** it requires `100 + 8 = 108 GiB`
  available (more than the ~83.5 GiB measured), and with the ~20.4 GiB active
  zed PSS would also exceed the 125.47 GiB physical total.
- **Exclusive-host mode eligibility: NO** on the current host. Exact blockers:
  active swap `/dev/zram0` (`swap_on`); undeclared >=1 GiB PSS competitors
  (`heavy_competitors`: desktop-editor 921699, kate 5762, firefox 4011,
  WebExtensions 4358) which are the active editor/agent/desktop baseline and
  must not be killed; standalone audit also sees `lock_not_held` because no
  launch holds the heavy lock. A launch under `cap.sh` would hold the lock, but
  swap must be off and the interactive baseline explicitly declared (or the
  host quiesced) before exclusive mode can be eligible.

## 4. Code and test verification (exact commands/results)

New/changed files:

- `tools/mem_policy.py` (new helper)
- `tools/cap.sh` (opt-in reserve/exclusive policy; legacy default unchanged)
- `tools/cap_rss.sh` (opt-in flags forwarding, pending-containment marker)
- `tools/mem_guard.sh` (opt-in reserve/exclusive policy; legacy default unchanged)
- `AGENTS.md` (§7a amendment documenting the opt-in replacement)
- `tests/test_mem_policy.py` (new focused tests)
- `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
- `research/receipts/xcii776-memory-policy-exclusive-host-audit.md` (this file)

Syntax and focused tests run sequentially (no concurrent heavy sessions):

```text
$ chmod +x tools/mem_policy.py && bash -n tools/cap.sh && bash -n tools/cap_rss.sh \
  && sh -n tools/mem_guard.sh && python3 -m py_compile tools/mem_policy.py
SYNTAX_OK

$ python3 tests/test_mem_policy.py
...
Ran 20 tests in 1.020s
OK
rc=0

$ bash tests/cap_preflight.sh
...
cap_preflight tests: 9 passed, 0 failed
ALL PASS
rc=0

$ bash tests/cap_defaults.sh
...
cap_defaults tests: 39 passed, 0 failed
ALL PASS
rc=0

$ sh tests/mem_guard.sh
...
mem_guard tests: 9 passed, 0 failed
ALL PASS
rc=0

$ bash tests/cap_heavy_lock.sh
...
cap_heavy_lock tests: 7 passed, 0 failed
ALL PASS
rc=0

$ bash tests/cap_group_kill.sh
...
CONTROL ps_after:
    PID    PGID STAT COMMAND
CONTROL PASS
rc=0

$ python3 tests/test_cap_rss.py
...
Ran 20 tests in 5.383s
OK
rc=0

$ python3 tests/test_rss_sampler.py
...
Ran 3 tests in 0.677s
OK
rc=0
```

Additional light end-to-end cap_rss probe with the fake-host seams (valid
reserve + exclusive gates, actual cgroup v2 scope, 128M cap):

```text
$ python3 - <<'PY'
# FakeHost temporary seams; invokes:
# tools/cap_rss.sh --policy reserve --reserve 8G --exclusive-host \
#   --exclusive-intent T11.122.1-cap-rss-probe 128M -- sh -c 'echo rss-reserve-probe-ok'
...
PY
rc= 0
stdout= rss-reserve-probe-ok
stderr= mem_policy: policy=reserve exclusive_host=1 cap_bytes=134217728 cap_kb=131072 available_bytes=107374182400 available_kib=104857600 available_gib=100.000 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=8724152320 required_available_kb=8519680 max_safe_cap_bytes=98784247808 max_safe_cap_gb=92 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/testcg cgroup_current_bytes=67108864 cgroup_effective_max=max containment=cgroup_only swap_active=no swap_devices=none lock_state=held lock_detail=flock_busy heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=T11.122.1-cap-rss-probe verdict=allow reason=ok blockers=none
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p958618-i961037.scope rss_cap_bytes=134217728 rss_cap=128M rc=0 memory.max=134217728 memory.swap.max=0 memory.peak_bytes=2351104 memory.peak_kb=2296 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=958593 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.058 rlimit_as=disabled
```

Test coverage summary:

- explicit-reserve calculation (`required = cap + reserve`, `max_safe_cap =
  floor(available - reserve)`), reserve changes threshold;
- refusal when available < cap + reserve and exact boundary allow;
- fail-closed PSI unavailable/high, containment unverified, cgroup mount /
  controller / `memory.current` / ancestor max checks;
- exclusive mode requires explicit intent, lock held, swap off, no competitor
  >= threshold (baseline declaration accepted/verified), available >= cap +
  margin (and separate margin);
- `cap.sh` under cgroup-only reserve mode runs without `RLIMIT_AS`; nested
  `cap.sh` under inherited cgroup-only contract also has no `RLIMIT_AS`;
  reserve without cgroup containment refused; `CAP_GUARD_OVERRIDE=1` refused;
- `cap_rss.sh` forwards new flags fail-closed; Decision 0026 200G hard limit
  and no-decision refusals unchanged (201G refused, 200G needs decision,
  17G without decision refused);
- `mem_guard.sh` reserve and exclusive gates;
- legacy tests remain green (above).

## 5. TODO status recommendation (no edit made by this subagent)

T11.122.1 acceptance is met by this decision/receipt/code/tests except that
T11.122.4 execution is not performed here (as required). The orchestrator
should mark T11.122.1 complete after its own verification/publication, and
record the T11.122.6 overlap removal of hardware procurement as tied to this
budget model. Do not mark T11.122.4 executed: exclusive-host mode is not
currently eligible (swap active, baseline competitors) and max safe cap is
75 GiB with the default 8 GiB reserve, not 100 GiB.
