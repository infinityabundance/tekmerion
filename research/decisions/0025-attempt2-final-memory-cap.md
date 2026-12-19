# 0025 — attempt-2 final memory cap authorization (max 28G, per-run)

- **Status:** Accepted (repository-owner review brief for T11.120.1;
  explicit per-run authorization above the 16G default)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>`
- **Decision record:** `research/decisions/0025-attempt2-final-memory-cap.md`
- **Related decisions:**
  - `research/decisions/0010-raised-memory-cap-16gb.md` (normal 16G maximum;
    unchanged for every other run)
  - `research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md`
    (cgroup v2 `cap_rss.sh`; default 6G, `MemorySwapMax=0`,
    `OOMPolicy=continue`)
- **Task:** T11.120.1 (P0) — attempt-2 final memory-limited kernel
  re-execution (at most one final run, preregistered)
- **Machine-readable authorization line (parsed by `tools/cap_rss.sh`):**

```text
authorized-max-gb: 28
```

## Context

Reserve3 attempt 2's kernel re-execution was capped at the 6G cgroup v2 RSS
limit (`research/sealed/reserve3/attempt2/reexecution/run-result.json`,
XCII.766): `memory.peak_bytes=6442450944` equals `memory.max`, `oom_kill=2`,
rc=137, no verdict. The repository-owner review for T11.120.1 explicitly
authorizes one final attempt-2 kernel re-execution with a raised cgroup RSS cap
above the normal 16G maximum, capped at 28G, and only for this run.

Host basis at decision time (recorded by the commands quoted; the exact
pre-launch snapshot is preserved under
`research/experiments/xcii773/prereg-resources.txt`):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          55           5           1          62          69
Swap:            125           0         125

$ grep -E 'MemTotal|MemAvailable|SwapTotal|SwapFree' /proc/meminfo
MemTotal:       131564140 kB
MemAvailable:   73301052 kB
SwapTotal:      131563516 kB
SwapFree:       131560492 kB

$ tools/mem_guard.sh --cap 28G
mem_guard: REFUSE: available=69G < 3 * class_cap=84G (class=custom, cap=28G); stop and report instead of running
mem_guard: available_gb=69 full_avg10=0.00 class=custom class_cap_gb=28 recommended_gb=23 chosen_gb=23 verdict=refuse reason=available_lt_3x_cap_stop_and_report_instead_of_running
rc=3

$ tools/mem_guard.sh --cap 23G
mem_guard: available_gb=69 full_avg10=0.00 class=custom class_cap_gb=23 recommended_gb=23 chosen_gb=23 verdict=allow reason=ok
rc=0
```

`MemAvailable` is ~69.9 GiB, below the 3 x 28G = 84G required by the
repository 3x preflight rule. Therefore 28G **must not** be run now: the
guard refuses it. The 3x rule yields a host-safe ceiling of
`floor(MemAvailable / 3) = 23 GiB` at this snapshot. The exact cap for the
single final run is frozen in the OTS-anchored final preregistration under
`research/sealed/reserve3/attempt2/reexecution/final/`; it must be
`<= 28G`, `<= floor(MemAvailable_bytes / 3)`, and pass
`tools/mem_guard.sh --cap <CAP>` with `verdict=allow` immediately before
launch.

## Decision

1. **Per-run authorization up to 28G.** For the single preregistered final
   attempt-2 kernel re-execution (T11.120.1) only, `tools/cap_rss.sh` may be
   invoked with an RSS cap (and matching `--as-cap`) above its normal 16G
   maximum, up to a hard ceiling of **28G**, **only** when the caller passes
   `--decision <path>` naming a readable decision record containing an
   `authorized-max-gb: <N>` line with `16 < N <= 28` and `requested cap <= N`.
   The decision path is recorded in the wrapper's summary line.
2. **The normal maxima are unchanged.** `tools/cap_rss.sh` keeps its default
   cap of **6G**. Caps up to **16G** work as before without a decision.
   Caps above 16G without an authorization decision are refused (exit 2) and
   nothing runs. Caps above the hard ceiling of **28G**, invalid limits, and
   malformed or missing decision files are always refused fail-closed (exit 2),
   regardless of any decision-file content. `tools/cap.sh` is not modified; for
   this single run its outer `RLIMIT_AS` is invoked at the same preregistered
   cap as defense in depth, as explicitly authorized by this per-run decision.
3. **3x availability rule and host-safe cap.** The final cap is chosen before
   any result as the guard-recommended host-safe value
   (`min(28G, floor(MemAvailable_bytes / 3))`, whole GiB) and must pass
   `tools/mem_guard.sh --cap <CAP>` (`verdict=allow`) and the `cap.sh`
   3x preflight. If `MemAvailable` is below 84G, 28G is not runnable and is
   not used. If the host cannot satisfy the 3x rule for the frozen cap at
   launch, the run stops and records the blocker; user applications are never
   killed to make room.
4. **One final run, preregistered and OTS-anchored.** The exact cap,
   `MemorySwapMax=0`, `OOMPolicy=continue`, wall-clock limits, exact command,
   pinned answer hash/size, historical driver/adjudicator/freeze digests and
   outcome policy are frozen in the OTS-anchored final preregistration before
   launch. Exactly one final run is executed; a capped outcome is recorded as
   `no verdict: resource limit` and the work stops; no retry, no second cap,
   no constructor/verifier/answer change after the result, and no coverage,
   admission, reserve or new-attempt claim is made. The target remains spent.
5. **1-second RSS sampling.** `tools/cap_rss.sh` adds an opt-in
   `--rss-log <path>` that runs `tools/rss_sampler.py` inside the verified
   cgroup scope to sample the scope's `memory.current` once per second with
   epoch/elapsed seconds, while `memory.peak` and `memory.events` (including
   `oom_kill`) are still reported. The sampler does not alter the measured
   command and fails closed before launch if the cgroup or log is unavailable.

## What did not change

- No default cap changed: `cap_rss.sh` default remains 6G; `cap.sh` and
  `AGENTS.md` §7a's normal 16G rule are unchanged for all other work.
- No sealed/frozen/OTS-anchored preregistration, `research/sealed/frozen.json`,
  coverage/evidence/reserve ledger, `TODO.md`, `src/**`, proof tree or
  historical receipt was modified.
- No answer text was or will be read/printed; the answer pin is hash/size only.
- No coverage, admission, reserve count or new attempt is claimed.
- No file over 8,388,608 bytes is created.

## Verification

Reported in `research/receipts/xcii773-attempt2-final-memory-run.md`:
`tests/test_cap_rss.py` (16G/28G authorization, refusal above 28G, decision
validation, sampler), `tests/test_rss_sampler.py`, `tests/mem_guard.sh`,
`tests/cap_defaults.sh`, `tests/cap_preflight.sh`, plus the final
preregistration/OTS hashes and the single run result.
