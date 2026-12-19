# 0028 — development-only 23G cgroup cap for the `tomont_p384` Stage‑0 memory diagnosis

- **Status:** Accepted (repository-owner review authorization for this
  development diagnosis only; not a sealed attempt, not a retry, not a
  coverage/admission/reserve decision)
- **Date:** 2026-12-19
- **Author:** T11.123.1/T11.123.2/T11.122.2/T11.121.3 implementation subagent
  under the repository-owner review brief
- **Decision record:** `research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md`
- **Related decisions:**
  - `research/decisions/0010-raised-memory-cap-16gb.md` (16G standard
    heavy-run default; unchanged for every other run)
  - `research/decisions/0025-attempt2-final-memory-cap.md` (per-run 28G
    authorization and 23G final cap for the sealed attempt-2 re-execution;
    **unchanged** and not reused as authority for this development diagnosis)
  - `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md`
    (cgroup-only enforcement / `no_verdict_resource`; unchanged)
  - `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
    (validated reserve policy and exclusive-host mode; unchanged)
- **Tasks:** T11.123.1 (Stage 0 root-cause profiling), T11.123.2 (mathematical
  memory ledger), T11.122.2 (per-phase diagnosis and ledger), T11.121.3
  (22.82 GiB blow-up diagnosis). Diagnostic scope only.
- **Machine-readable authorization line (parsed by `tools/cap_rss.sh`):**

```text
authorized-max-gb: 23
```

## Context and scope

The review brief for T11.123.1/T11.123.2/T11.122.2/T11.121.3 asks for a
development-only per-phase/per-tactic memory diagnosis of the spent
`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` development row, using the
pinned answer as hash/size only and never reading or printing answer text or
protected proof paths. Decision 0025 authorizes a 23G final cap only for the
single sealed attempt-2 re-execution; it is not reused here. This decision
records repository-owner review authorization for **this development
diagnostic only**, with no sealed claim.

The diagnosis generates a disposable `--mode phase` development copy through
the frozen/current emitter from the public query/object, records the pinned
answer SHA-256 and size only, compiles the measurement-only probe
`tools/tomont_memory_probe.ml` into a throw-away helper-library copy, and runs
the unmodified `tools/sealed_capture.sh` under the capped wrapper. It does not
modify the pinned answer, the frozen engine, the sealed manifests, or any
sealed/frozen evidence. It creates no new attempt, no retry spend, no coverage
claim, and no admission/reserve change.

## Host basis at decision time (2026-12-19, read-only checks)

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          44          44           1          34          81
Swap:            125           0         125

$ grep -E 'MemTotal|MemAvailable|SwapTotal|SwapFree' /proc/meminfo
MemTotal:       131564140 kB
MemAvailable:    84814332 kB
SwapTotal:      131563516 kB
SwapFree:       131029692 kB

$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.05 avg300=0.06 total=1068660
full avg10=0.00 avg60=0.05 avg300=0.06 total=1062900

$ cat /proc/swaps
Filename                                Type            Size            Used            Priority
/dev/zram0                              partition       131563516       533824          100

$ python3 tools/mem_policy.py audit --policy reserve --cap-kb 24117248 --cgroup-only
mem_policy: policy=reserve exclusive_host=0 cap_bytes=24696061952 cap_kb=24117248 available_bytes=86399918080 available_kib=84374920 available_gib=80.466 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=33285996544 required_available_kb=32505856 max_safe_cap_bytes=77809983488 max_safe_cap_gb=72 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/active-editor.service cgroup_current_bytes=76643389440 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none

$ tools/mem_guard.sh --cap 23G
mem_guard: available_gb=80 full_avg10=0.00 class=custom class_cap_gb=23 recommended_gb=26 chosen_gb=23 verdict=allow reason=ok
```

Honest host state: swap is active (`/dev/zram0`, but `cap_rss.sh` enforces
`memory.swap.max=0` on the transient scope so workload swap escape is
prevented); the interactive editor process was the large existing host
consumer (~22–23 GiB PSS at audit time). Therefore `--exclusive-host` is
**ineligible/not used** (it requires swap off and no competitor above the 1 GiB
threshold). The opt-in validated **reserve policy** (`--policy reserve`,
default 8 GiB reserve, PSI gate, verified cgroup v2 memory controller and
`memory.current`, fail-closed) is the policy used: `MemAvailable` (~80.5 GiB)
far exceeds `cap 23G + reserve 8G = 31G`, PSI full avg10 = 0.00, and the
cgroup `memory.max` is the only workload memory limit (nested `cap.sh`
RLIMIT_AS is disabled by the cgroup-only contract). This decision does not
claim that a cgroup caps system-wide memory.

## Decision

1. **Authorization for this development diagnosis only.** For the
   development-only memory-diagnosis runs of
   `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` under
   `tools/tomont_memory_diagnosis.py`, `tools/cap_rss.sh` may be invoked with
   `--decision research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md`
   and a requested cap **at most 23G**. The requested cap will be **23G**
   unless the fail-closed reserve policy refuses at launch; if it refuses, the
   launch stops and the blocker is recorded rather than bypassing the guard.
   Caps above 23G are not authorized by this record. The normal `cap.sh` /
   `cap_rss.sh` maxima and every other decision remain unchanged.
2. **Strict cgroup-only policy.** Use `tools/cap_rss.sh` standalone with
   `--policy reserve` (default 8 GiB reserve), `--decision <this record>`,
   `--rss-log <path>` (1 s cgroup sampling), and a matching cap of 23G. The
   transient cgroup v2 scope must verify `memory.max` and
   `memory.swap.max=0` before running; nested `tools/cap.sh` uses the
   cgroup-only contract (`rlimit_as=disabled`); no `RLIMIT_AS` address-space
   ceiling is applied to the diagnostic kernel. Every fail-closed guard
   (single heavy-session lock, reserve/PSI/cgroup preflight, malformed or
   over-limit cap refusal, timeout/group kill) stays in force and is never
   bypassed. Only one heavy process runs at a time; `free -g` is checked
   immediately before launch and recorded in the receipt.
3. **Memory-safe cap and honest reporting.** The 23G cgroup cap is a diagnostic
   ceiling matching the preserved XCII.773 ceiling plateau; hitting it is
   recorded as a capped/OOM result, not as levelling or a mathematical
   refutation. Swap state and the existing interactive competitor are reported
   honestly; no process is killed to make room. If the reserve policy or a
   guard refuses, the run is not forced and the exact blocker is reported.
4. **No sealed/retry/coverage effect.** This authorization does not authorize
   the sealed attempt-2 re-execution, any reserve-id spend, any retry, any
   change to the pinned answer/engine/assumptions/knowledge, any coverage or
   admission claim, or any new attempt. The development row remains spent.
   Answer text is never read or printed; pinned answer is hash/size only;
   protected proof paths are never inspected; `research/axis-a/proof-consultations.jsonl`
   stays at 0 lines.
5. **Bounded probes are also covered.** Smaller development/synthetic probes
   under `tools/cap_rss.sh` or `tools/cap.sh` (at caps <=16G without this
   record, or <=23G with this record) follow the same cgroup-only,
   one-heavy-process, fail-closed rules and are recorded in the receipt.

## What did not change

- No sealed/frozen/OTS-anchored preregistration, `research/sealed/frozen.json`,
  coverage/evidence/reserve ledger, `TODO.md`, `src/**`, frozen engine/answer,
  proof tree, or historical receipt was modified.
- No answer text was or will be read or printed; the pinned answer pin is
  hash/size only.
- No file over 8,388,608 bytes is committed as evidence.

## Verification

Receipt `research/receipts/t11_123_1-tomont-memory-diagnosis.md` records the
actual pre-run host snapshot, the exact capped commands, the measured phase
table/hotspot or exact blocker, the memory-ledger tool/tests, and focused test
outputs. The decision record itself contains no claim of a mathematical verdict.
