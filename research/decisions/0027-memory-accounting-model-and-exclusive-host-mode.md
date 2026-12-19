# 0027 — Evidence-based memory accounting model and fail-closed exclusive-host mode

- **Status:** Proposed for repository-owner acceptance (T11.122.1 implementation;
  pending orchestrator verification and publication)
- **Date:** 2026-12-19
- **Author:** T11.122.1 implementation subagent
- **Decision record:** `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
- **Related decisions:**
  - `research/decisions/0010-raised-memory-cap-16gb.md` (16G standard
    heavy-run default and explicit-cap rule; unchanged)
  - `research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md`
    (`tools/cap_rss.sh`, `MemorySwapMax=0`, `OOMPolicy=continue`)
  - `research/decisions/0025-attempt2-final-memory-cap.md` (per-run 28G
    authorization; unchanged)
  - `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md`
    (cgroup-only enforcement, `no_verdict_resource`, 200G authorization and
    hard maximum; unchanged)
- **Tasks:** T11.122.1 (primary), T11.122.6 overlap (remove hardware
  procurement as an execution blocker; do not use this decision to authorize
  any run or spend)
- **Receipt:** `research/receipts/xcii776-memory-policy-exclusive-host-audit.md`
- **New cap authorization:** none. This decision does **not** add or change any
  `authorized-max-gb` / `authorized-hard-max-gb` line. Decision 0026 remains
  the sole 200G authorization and hard maximum; caps above 200G are still
  refused by `tools/cap_rss.sh`.

## Context

The repository rule in `AGENTS.md` §7a required, before any long run, an
availability check of `MemAvailable >= 3 × cap`. That rule was introduced as a
conservative preflight proxy for host safety, not as a memory accounting model.
The T11.122 review asks whether the blanket 3× rule duplicates correctly
enforced cgroup v2 accounting, and asks for an evidence-based replacement with
an explicit host safety reserve, aggregate in-cgroup accounting, PSI pressure,
fail-closed containment, and a separate exclusive-host mode.

The legacy rule remains the **default** in `tools/cap.sh` and
`tools/mem_guard.sh`, so existing per-process `RLIMIT_AS` runs keep their
behaviour and tests. The new model is opt-in only (`--policy reserve` /
`CAP_GUARD_POLICY=reserve`; `--exclusive-host`).

## What cgroup v2 does and does not account for

From the verified kernel documentation (citations below):

- **`memory.current`** is the total memory currently used by the cgroup **and
  its descendants**. The memory controller tracks userland page cache and
  anonymous memory, kernel data structures such as dentries and inodes, and TCP
  socket buffers. Documentation notes this coverage is “not completely
  water-tight” and may expand.
- **`memory.max`** is the hard memory limit for the cgroup (and descendants).
  When usage reaches the limit and cannot be reclaimed, the OOM killer is
  invoked **inside the cgroup**; per `memory.oom.group` documentation, an OOM
  invoked in a cgroup does not kill tasks outside that cgroup. Under certain
  circumstances usage may go over the limit temporarily, and some allocation
  kinds do not invoke the OOM killer (they may return `-ENOMEM` or retry).
- **`memory.high`** is a throttle/reclaim boundary, not an OOM boundary; usage
  can be breached under extreme conditions. It is not the hard cap used here.
- **`memory.swap.max`** limits swap usage for the cgroup; `0` prevents the
  cgroup’s anonymous memory from being swapped out. `memory.swap.current`
  reports cgroup swap usage.
- **`memory.events`** reports hierarchical counters (`low`, `high`, `max`,
  `oom`, `oom_kill`, `oom_group_kill`, `sock_throttled`). `max`/`oom` indicate
  the cgroup boundary was reached; `oom_kill` counts killed processes.
- **`memory.pressure`** exposes per-cgroup PSI (`some`/`full` avg10/avg60/avg300
  and total stall time). System-wide pressure is `/proc/pressure/memory`.
- **Not accounted for / not protected:** processes outside the cgroup; host
  kernel, desktop, driver, DMA/pinned and unrelated page-cache pressure;
  system-wide availability; other cgroups’ growth; global OOM selection outside
  the cgroup; host swap state; and system-wide overcommit. A cgroup limit is
  aggregate containment of the workload, **not** a system-wide memory cap and
  not a reservation against external processes.
- **`MemAvailable`** (from `/proc/meminfo` and `free`) is an estimate of memory
  available to start new applications without swapping, derived from free
  memory, reclaimable slab, file LRU lists and zone low watermarks. It is not a
  guarantee against concurrent growth; the explicit reserve exists to cover
  that gap.

## What the 3× rule did and did not protect against

The 3× preflight did not enforce aggregate memory: with per-process
`RLIMIT_AS`, a tree of N processes could still consume about N× the limit.
It was a heuristic availability check that:

- **did** refuse launches when host `MemAvailable` was low relative to the
  requested per-process cap, offering coarse protection against intentionally
  large caps;
- **did not** account for the actual aggregate workload limit, the host
  desktop/editor baseline, PSI stalling, swap state, cgroup containment, or
  cgroup leaf counters;
- **over-reserved** by an arbitrary factor (2× extra beyond the cap) once a
  correctly enforced aggregate cgroup `memory.max` exists, blocking legitimate
  caps that fit inside host availability plus an explicit reserve;
- **did not validate** that the stated mechanism actually bounded the tree.

With cgroup-only enforcement (`tools/cap_rss.sh` verifying `memory.max` and
`memory.swap.max=0` inside the scope before the command runs), the workload
tree’s charged aggregate memory is bounded by the cgroup. Host safety then
needs: (a) a verified aggregate containment boundary, (b) an availability
preflight with an explicit reserve, (c) pressure/PSI observation, and (d)
fail-closed checks on unknown state. The new model implements exactly those,
and states explicitly that the cgroup does not cap system-wide memory.

## Accounting model and formulas

All byte values are exact from `/proc/meminfo` in the opt-in helper
(`tools/mem_policy.py`); the legacy path is untouched.

Let:

- `A` = `MemAvailable` bytes (from `/proc/meminfo`; unreadable/absent is
  fail-closed).
- `C` = requested cap bytes = the cgroup `memory.max` that `cap_rss.sh` will
  verify inside the scope.
- `R` = explicit host safety reserve bytes. Default `8 GiB` (explicit
  `--reserve <MEM>`; must be positive). The default is a deliberate explicit
  parameter, not a hidden multiplier: it is host headroom above `MemAvailable`
  for desktop/editor growth, kernel/slab/page-cache churn and measurement
  estimation error.
- `M` = explicit exclusive-host margin bytes. Default `M = R`; explicit
  `--margin <MEM>` in exclusive mode only (must be positive).

Reserve policy:

```text
required_available = C + R
max_safe_cap       = max(0, A - R)
allow              <=> A >= C + R
                      AND containment verified
                      AND PSI gate passes
```

Exclusive-host mode (requires reserve policy):

```text
required_available = C + M
max_safe_cap       = max(0, A - M)
allow              <=> A >= C + M
                      AND reserve gates above
                      AND explicit non-empty exclusive intent
                      AND single heavy-session lock held
                      AND swap off
                      AND no undeclared heavy competitor
```

`max_safe_cap` is reported in whole GiB (floor) and exact bytes.

### Gates and safety invariants

1. **Aggregate containment (fail-closed).**
   - Reserve/exclusive policy in `tools/cap.sh` requires the cgroup-only
     contract (explicit `--no-rlimit` from `tools/cap_rss.sh` standalone with
     `TEKMERION_CAP_RSS_PENDING=1`, or the verified inherited
     `TEKMERION_CAP_CGROUP_ONLY/REPO/OWNER_PID` contract). A per-process-only
     `RLIMIT_AS` invocation is refused under the new policy.
   - `tools/mem_policy.py` requires: unified cgroup v2 mount in
     `/proc/mounts`; `memory` in the root `cgroup.controllers`; a `0::`
     cgroup v2 path; readable `memory.current` for the process cgroup; and any
     finite ancestor `memory.max` must be `>= C` (otherwise the requested cap
     cannot be realised).
   - `tools/cap_rss.sh` still verifies inside the created scope that
     `memory.max == requested bytes` and `memory.swap.max == 0` before running
     the command, refusing otherwise. `OOMPolicy=continue` keeps reporting
     alive after OOM; `memory.events` reports `max`/`oom`/`oom_kill`.
   - No claim is made that the cgroup caps system-wide memory.

2. **Explicit reserve and availability.** `A >= C + R` (or `C + M` in
   exclusive mode) is required. `A < required` refuses with exit 3 and runs
   nothing. `CAP_GUARD_OVERRIDE=1` is refused in the validated/exclusive modes
   (it remains test-only for the legacy 3× path).

3. **PSI pressure gate.** `/proc/pressure/memory` must be readable and provide
   `some` and `full` `avg10`; missing/malformed refuses (`psi_unavailable`).
   Defaults: refuse if `full avg10 > 10.0%` or `some avg10 > 50.0%`. The
   thresholds are explicit flags (`--psi-full-max`, `--psi-some-max`).

4. **Exclusive-host mode (additional hard gates).**
   - **Explicit intent:** non-empty `--exclusive-intent <text>` (or
     `CAP_GUARD_EXCLUSIVE_INTENT`); missing is refused
     (`exclusive_intent_missing`).
   - **Single heavy-session lock held:** `tools/cap.sh` acquires the lock
     before preflight; the helper probes the same `.bench/.heavy.lock` with a
     non-blocking `flock` (busy = held) or checks `.bench/.heavy.lock.d/pid`
     for a live PID. Free or unknown lock state is refused
     (`lock_not_held` / `lock_state_unknown`).
   - **Swap off:** requires no data rows in `/proc/swaps` and `SwapTotal == 0`
     in `/proc/meminfo`; unreadable/missing/contradictory swap state is
     refused (`swap_state_unknown`); active swap is refused (`swap_on`). This
     is a host-level condition; cgroup `memory.swap.max=0` remains the
     workload-level swap boundary in both modes.
   - **No other heavy processes:** any process other than the helper and the
     wrapper PID (`--exclude-pid`), with PSS >= 1 GiB (`--heavy-threshold-bytes`
     default 1,073,741,824; RSS used as fallback when `smaps_rollup` is
     unreadable), is a competitor. An interactive baseline process may be
     declared explicitly with `--baseline-pid <pid>`; declared PIDs must exist
     and are reported with comm/PSS/RSS, otherwise `baseline_pid_missing`.
     Undeclared competitors refuse (`heavy_competitors`). Nothing is killed or
     restarted.
   - **Availability:** `A >= C + M`; otherwise
     `available_lt_cap_plus_margin`.
   - **Unknown state fails closed:** unreadable meminfo/PSI/swaps/proc/cgroup,
     unverifiable lock, unreadable cgroup `memory.current` etc. return refusal
     (exit 3); malformed options return exit 2.

5. **Limitations.** The model bounds the workload via cgroup v2 and adds host
   headroom via `R`/`M`; it does not reserve memory against adversarial or
   unobserved external growth, and `MemAvailable` is an estimate. Non-exclusive
   reserve policy may run while host swap is active because the cgroup’s
   `memory.swap.max=0` prevents workload swap escape; exclusive-host mode
   additionally requires host swap off.

## Implementation

- **`tools/mem_policy.py`** (new small helper): parses exact `/proc/meminfo`,
  PSI, cgroup v2 mount/controller/current/limits, swap state, heavy lock
  state, and process PSS/RSS competitors; emits one machine-readable
  `mem_policy:` line and returns 0 allow / 3 refuse / 2 config error. `audit`
  subcommand performs the same read-only evaluation for receipts. Test seams
  are `MEM_POLICY_*` paths plus CLI overrides; no test-only safety bypass.
- **`tools/cap.sh`**: legacy 3× preflight and messages unchanged by default.
  Adds `--policy reserve`, `--reserve`, `--margin`, `--exclusive-host`,
  `--exclusive-intent`, `--baseline-pid`, plus `CAP_GUARD_*` env equivalents.
  Reserve/exclusive policy requires cgroup-only containment and refuses
  `CAP_GUARD_OVERRIDE=1`; calls the helper after acquiring the heavy-session
  lock and before launching anything. `--no-rlimit` + inherited cgroup-only
  contract still applies no `RLIMIT_AS`.
- **`tools/cap_rss.sh`**: adds/forwards the same opt-in flags and env to the
  outer `tools/cap.sh`; exports `TEKMERION_CAP_RSS_PENDING=1` for standalone
  re-exec so the preflight can verify containment intent, then clears it in
  the verified scope where the inherited cgroup-only contract applies.
  Decision 0026 cap authorization (16G normal, 28G default hard, 200G
  authorized/hard for decision 0026, above 200G refused) is unchanged.
- **`tools/mem_guard.sh`**: legacy POSIX path unchanged. Adds `--policy
  reserve`, `--cgroup-only`, `--reserve`, `--margin`, `--exclusive-host`,
  `--exclusive-intent`, `--baseline-pid`, delegating to the helper with the
  same fail-closed gates.
- **`AGENTS.md` §7a amendment:** the 3× rule remains the default for
  per-process `RLIMIT_AS` runs; the opt-in validated reserve policy and
  exclusive-host mode are documented for cgroup-only `cap_rss.sh` runs. The
  16G proof default is unchanged.
- **Tests:** `tests/test_mem_policy.py` (20 tests) covers explicit-reserve
  calculation, refusal below `cap + reserve`, PSI/containment/cgroup
  fail-closed checks, exclusive intent/lock/swap/competitor/baseline/margin
  gates, `cap.sh` cgroup-only no-`RLIMIT_AS` and nested inherited contract,
  `cap_rss.sh` forwarding, `mem_guard.sh` reserve/exclusive checks, and the
  unchanged 200G decision limits. Existing cap tests were rerun: see receipt.

## Host audit and maximum safe execution budget (this host)

Snapshot details and verbatim command output are in
`research/receipts/xcii776-memory-policy-exclusive-host-audit.md`.

- Host kernel: `Linux 7.3.9-2-cachyos x86_64`; cgroup v2 mounted at
  `/sys/fs/cgroup`; root controllers include `memory`; current user cgroup is
  under `app.slice/active-editor.service`
  with `memory.current` 31,648,735,232 bytes (~29.5 GiB), `memory.max=max`,
  `memory.swap.max=max`.
- RAM total 131,564,140 kB (125.469 GiB). Measured `MemAvailable` during the
  audit snapshots was ~87.46–87.55 million kB (about 83.4–83.5 GiB). `free -b`
  recorded available 89,639,084,032 bytes (83.48 GiB). PSI full/some avg10
  were 0.00%.
- Host swap is **active**: `/dev/zram0`, total 131,563,516 kB (~125.5 GiB),
  used ~2.8 MB (`swapon --show` and `/proc/swaps`).
- Top process holder: `desktop-editor` PID `921699`, RSS 21,636,848 kB,
  PSS 21,427,573 kB (~20.4 GiB PSS) — the active editor/agent ancestor (the
  audit/agent processes descend from this PID). It is **not closable/killed**;
  no kill/restart was performed. Other heavy baseline: `kate` PID `5762`
  (RSS 3,493,836 kB, PSS 3,408,186 kB), `firefox` PID `4011`
  (RSS 2,640,644 kB, PSS 2,037,876 kB), `WebExtensions` PID `4358`
  (RSS 1,842,600 kB, PSS 1,683,563 kB). Firefox family total PSS 14,427,640 kB
  across 33 processes; plasma/kwin group PSS 1,896,567 kB; chrome 17
  processes PSS 1,848,414 kB. All processes total PSS 46,652,600 kB
  (~44.5 GiB), RSS 60,107,792 kB (~57.3 GiB).
- **Maximum safe cap (reserve policy, default 8 GiB reserve):**
  `floor((MemAvailable - 8 GiB)/1 GiB)`. At `MemAvailable = 87,547,176 kB`
  (83.491 GiB), `max_safe_cap = 75 GiB` (floor; ~75.49 GiB exact). At 4 GiB
  reserve it is 79 GiB; at 12 GiB it is 71 GiB; at 16 GiB it is 67 GiB.
  **100 GiB is not safely available:** a 100 GiB cap needs 108 GiB available
  with the default reserve, far above the ~83.5 GiB measured; additionally
  100 GiB workload + ~20 GiB active editor PSS + 8 GiB reserve exceeds the
  125.47 GiB physical total.
- **Exclusive-host eligibility now: NO.** The helper audit reports
  `verdict=refuse reason=swap_on blockers=swap_on,lock_not_held,heavy_competitors`
  (the standalone audit does not hold the launch lock; at launch `tools/cap.sh`
  would hold it). Exact blockers for an exclusive-host launch:
  1. active swap `/dev/zram0` (swap off is required and was not changed);
  2. undeclared heavy competitors above 1 GiB PSS: `921699 desktop-editor`,
     `5762 kate`, `4011 firefox`, `4358 WebExtensions`. These are the active
     editor/agent/desktop baseline; they must not be killed. Exclusive mode
     would require an explicit baseline declaration for them (and still swap
     off), or an actually quiesced host.

No process was killed or restarted; no cgroup was modified; no proof/build or
frozen/sealed/answer path was read or written.

## Citations (verified 2026-12-19)

- Linux kernel documentation, **Control Group v2** (Memory controller:
  `memory.current`, `memory.high`, `memory.max`, `memory.peak`, `memory.events`,
  `memory.swap.current`, `memory.swap.max`, `memory.pressure`, memory ownership
  and OOM inside cgroup): <https://docs.kernel.org/admin-guide/cgroup-v2.html>
- Linux kernel documentation, **PSI – Pressure Stall Information** (`some`/
  `full` avg10/avg60/avg300; cgroup2 interface): <https://docs.kernel.org/accounting/psi.html>
- Linux kernel documentation, **The /proc Filesystem** (`MemAvailable`,
  `MemFree`, `SReclaimable`, `smaps_rollup` PSS, `VmRSS`/`VmHWM`,
  `oom_score_adj`): <https://www.kernel.org/doc/html/latest/filesystems/proc.html>
- Linux kernel documentation, **Memory Management Concepts** (page cache,
  anonymous memory, reclaim, zones, OOM killer): <https://docs.kernel.org/admin-guide/mm/concepts.html>
- systemd manual, **systemd.resource-control** (`MemoryMax`, `MemoryHigh`,
  `MemorySwapMax`, delegation): <https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html>
- Local inspection: `/proc/meminfo`, `/proc/pressure/memory`, `/proc/swaps`,
  `/proc/<pid>/status`, `/proc/<pid>/smaps_rollup`, `/proc/self/cgroup`,
  `/proc/mounts`, `/sys/fs/cgroup/cgroup.controllers`,
  `/sys/fs/cgroup/.../memory.*`; kernel `7.3.9-2-cachyos`. No local kernel
  `Documentation/` source tree was present (`/usr/share/doc/linux-cachyos`
  package docs only).

## What did not change

- Default 16G proof cap and legacy 3× preflight behaviour (including legacy
  tests) are unchanged.
- Decision 0026 cap authorization and hard 200G refusal are unchanged; no new
  authorization line was added.
- No historical receipt, `.ots` file, sealed/frozen reserve artifact, proof
  path (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml`), answer text, or frozen engine was read or
  modified; no TODO.md edit; no commit/push (orchestrator verifies and
  publishes).
- No running process was killed, restarted, or moved; no cgroup limits were
  changed.
