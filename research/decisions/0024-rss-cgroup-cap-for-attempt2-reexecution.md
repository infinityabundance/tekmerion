# 0024 — cgroup v2 RSS cap for the attempt-2 kernel re-execution

- **Status:** Accepted (T11.119.1 / XCII.765; repository-owner brief)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>`
- **Related decisions:** `research/decisions/0010-raised-memory-cap-16gb.md`
  (16G maximum and explicit-cap rule; unchanged)
- **Related receipt:** `research/receipts/xcii765-attempt2-reexecution-preparation.md`
- **Tasks:** T11.119.1 (RSS cap + diagnosis + rehearsal), T11.119.2 (answer pin)

## Context

Reserve3 attempt 2 ran the cold kernel under `tools/cap.sh --timeout 1200 2G`
and the kernel aborted with rc=134:
`Fatal error: allocation failure during minor GC`.  The recorded peak RSS of
the cold kernel was `inner_max_process_vmhwm_kb=1831916` kB
(`inner_sampled_group_peak_rss_kb=1831916`), which is **below** the 2G limit
`2097152` kB by `265236` kB (peak = 87.35% of the limit).  The recorded cap
mechanism is `RLIMIT_AS` via `ulimit -v` (address space), not RSS: the OCaml
runtime reserves more virtual address space than the RSS it touches, so an
address-space exhaustion aborts the minor GC even while touched RSS is under
2G.  A 128M `cap.sh` probe confirmed the mechanism: a 300 MB `mmap` failed
with `ENOMEM` at `rss_maxrss_kb=13684`.

A cgroup v2 user-scoped transient scope caps **memory** (RSS + page cache
charged to the cgroup) rather than virtual address space.  The user-scoped
route was verified on this host:

```text
$ systemd-run --user --scope --quiet -p MemoryMax=1G -p MemorySwapMax=0 -- sh -c '...'
cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p363045-i382133.scope
memory.max=1073741824
memory.swap.max=0
...
```

and a 128M scope with `OOMPolicy=continue` killed a bounded 300 MB Python
allocation with `inner_rc=137`, `memory.peak=134217728`, `memory.events`
`max 38`, `oom 1`, `oom_kill 1`.  Earlier the note in `tools/cap.sh` said
`systemd-run -p MemoryMax=` was accepted but not applied; the verified route
is the user-scoped `--user --scope` form with `memory.max` read back inside the
scope.  `systemctl --user is-system-running` reports `degraded`, but the user
manager starts verified transient scopes normally.

Host basis at decision time:

```text
Mem: total 125 GiB, available 85 GiB (Swap 125 GiB, free 125 GiB)
mem_guard: available_gb=85 full_avg10=0.00 class=custom class_cap_gb=6
           recommended_gb=28 chosen_gb=6 verdict=allow reason=ok
```

`85 GiB >= 3 x 6 GiB = 18 GiB`, so the existing 3x preflight allows 6G.

## Decision

1. **Add a generic RSS-cap wrapper, `tools/cap_rss.sh`.**
   - Usage:
     `tools/cap_rss.sh [--timeout <secs>] [--as-cap <MEM>] [--cap <MEM>] [<RSS_MEM>] -- <command> [args...]`.
   - `<RSS_MEM>` defaults to **6G** when omitted and is parameterised; caps
     above **16G** (including `--as-cap`) are refused (exit 2, decision 0010
     maximum), as are invalid limits and a missing command.
   - The wrapper runs the command in a transient user scope with
     `-p MemoryMax=<bytes> -p MemorySwapMax=0 -p OOMPolicy=continue`.
     `MemorySwapMax=0` prevents swap escape and `OOMPolicy=continue` keeps the
     scope's reporting shell alive after an OOM kill so `memory.peak` and
     `memory.events` can be read.  Inside the scope it verifies that
     `memory.max` equals the requested bytes and `memory.swap.max` is `0`
     **before** running the command; a missing or mismatch is a refusal
     (exit 3), never a silent fallback to `RLIMIT_AS` alone.
   - Standalone invocation re-execs through `tools/cap.sh`, so it inherits the
     single-heavy-session lock (exit 75 on concurrency), the memory-availability
     preflight, the wall-clock timeout/group kill, and `RLIMIT_AS` defense in
     depth (default `--as-cap 16G`).  When invoked under an existing
     `tools/cap.sh` (the intended form,
     `tools/cap.sh --timeout ... 16G -- tools/cap_rss.sh 6G -- ...`), the outer
     lock/preflight/RLIMIT_AS apply and no second lock is taken.
   - It reports the command's rc (passed through unchanged), the scope cgroup
     path, `memory.max`, `memory.swap.max`, `memory.peak` (bytes and kB),
     `memory.events` (`max`, `oom`, `oom_kill`, `oom_group_kill`), and the
     ordinary `cap.sh` summary line remains.
2. **Keep `RLIMIT_AS` as defense in depth, never as the sole cap.**  The 16G
   `cap.sh` address-space ceiling (`decision 0010`) remains; the aggregate
   cgroup `memory.max` is the RSS limit for the attempt-2 re-execution at 6G.
   No single heavy process runs outside the lock.
3. **Use 6G for the protected attempt-2 kernel re-execution** (T11.119.3, to be
   preregistered and OTS-anchored before running).  This decision does not
   execute that protected re-execution and does not by itself admit coverage or
   change reserve state.  The private ARM p384 rehearsal under the exact 6G cap
   succeeded: `CheckedVerdict ... status=checked`, rc=0, cgroup
   `memory.peak_bytes=397033472` (`memory.peak_kb=387728`), cold kernel
   `max_process_vmhwm_kb=315468`, `oom_kill=0`.
4. **Tests are permanent and generic.**  `tests/test_cap_rss.py` exercises
   refusal above 16G, invalid/missing arguments, the 6G default,
   128M bounded-allocation success, 128M bounded-allocation OOM kill
   (`rc=137`, `oom_kill>=1`), argument/exit-status passthrough, refusal when
   cgroup enforcement is unavailable, and the single-heavy-session lock
   (exit 75).  Cgroup-dependent tests skip honestly if the host probe fails.
   The existing cap tests remain unchanged and pass.

## What did not change

- No sealed/frozen/OTS-anchored file, `TODO.md`, coverage/evidence ledger,
  reserve count, `research/sealed/frozen.json`, or proof tree was modified.
- No answer text was read; the answer pin is hash/size only.
- No protected attempt-2 kernel re-execution was run in this task.
- No file over 8,388,608 bytes was created.

## Verification (XCII.765 evidence)

- `bash tests/cap_defaults.sh` — 39 passed, 0 failed.
- `bash tests/cap_preflight.sh` — 9 passed, 0 failed.
- `bash tests/cap_heavy_lock.sh` — 7 passed, 0 failed.
- `bash tests/cap_group_kill.sh` — `CONTROL PASS`, rc=0.
- `python3 tests/test_cap_rss.py` — 8 tests, OK.
- Evidence files and hashes are in
  `research/receipts/xcii765-attempt2-reexecution-preparation.md`.
