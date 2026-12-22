# 0037 — Existing-host exclusive-budget continuation protocol (T11.122.6)

- **Status:** Recorded protocol; no proof run is executed or claimed by this record.
- **Date:** 2026-12-22
- **Tasks:** T11.122.6 (primary), T11.122.4, T11.121.1 (reopened from
  hardware-blocked to existing-host exclusive mode)
- **Related decisions:**
  - `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
    (reserve policy, fail-closed exclusive-host gates, host audit method)
  - `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md`
    (cgroup-only enforcement, outcome label `no_verdict_resource`, 200G
    continuation preregistration)
  - `research/decisions/0025-attempt2-final-memory-cap.md` (historical 23G
    XCII.773 cap; preserved)
  - `research/decisions/0010-raised-memory-cap-16gb.md` (normal 16G proof cap)
- **Preserved evidence (kept separate and immutable):**
  - `research/receipts/xcii773-attempt2-final-memory-run.md`
  - `research/sealed/reserve3/attempt2/reexecution/final/` (original final
    preregistration, `.ots`, run-result and preflight evidence)
  - `research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json`
    and `.ots` (the 200G OTS-anchored plan is not edited or re-anchored here)
  - `research/receipts/xcii775-resource-corrected-continuation-prereg.md`
- **Non-claim:** This record does **not** execute the pinned proof, produce a
  verdict, change XCII.773, change coverage/admission/reserve, or claim that the
  pinned target fits the existing-host budget. The remaining resource and
  authorization blocker is recorded in §5.

## 1. Purpose

Remove external hardware procurement (200G/128G rental or purchase) as an
execution prerequisite for the attempt-2 continuation, while keeping the
original XCII.773 evidence preserved and separately classified. The
continuation is tied to the **existing-host safe exclusive budget** derived by
the already implemented reserve policy and the existing `tools/cap.sh` /
`tools/cap_rss.sh` enforcement wrappers.

## 2. Safe cap derivation (measured, not invented)

Policy (decision 0027, native `mem_policy`): reserve policy with the default
8 GiB explicit host reserve computes

```text
max_safe_cap_bytes = MemAvailable_bytes - reserve_bytes
max_safe_cap_gb    = floor(max_safe_cap_bytes / 1 GiB)
```

The actual host snapshot taken for this record is in
`research/receipts/t11_121_122-measurements/{host_meminfo_swap.txt,safe_cap_calc.txt,mem_policy_reserve_audit.txt,mem_policy_exclusive_audit.txt}`.
At the snapshot:

- `MemTotal` = `131,564,140 kB` (`125.469 GiB`, the existing 125.45 GiB host);
- `MemAvailable` = `107,421,576 kB` (`102.445 GiB` at the safe-cap calculation;
  the native policy audit recorded `available_gib=102.450` / `available_kib=107,426,672`);
- default reserve = `8 GiB` (`8,589,934,592 B`);
- `max_safe_cap_kB=99,032,968`, `max_safe_cap_GiB=94.445`, **floor = 94 GiB**;
- the native `mem_policy audit --policy reserve --cgroup-only` output reports
  `max_safe_cap_bytes=101,414,977,536 max_safe_cap_gb=94`.

Therefore the exact safe cap for the current snapshot is **94 GiB**, computed
by the policy, not chosen by hand. The cap must be re-derived immediately
before any future launch with the same commands; if `MemAvailable` changes, the
new policy output controls. `100 GiB` is not currently the policy-safe cap:
`required_available_bytes = 100 GiB + 8 GiB = 108 GiB`, while the measured
`MemAvailable` is ~102.45 GiB.

## 3. Exclusive-host gates (current state: not eligible)

The native exclusive-host audit on the same snapshot reports:

```text
verdict=refuse reason=swap_on blockers=swap_on,lock_not_held,heavy_competitors
swap_active=yes swap_devices=/dev/zram0
heavy_threshold_bytes=1073741824 heavy_competitors=1 heavy_pids=62209:rustc:1901900
```

Exact gates that must hold before a launch, from decision 0027 and the existing
`tools/cap_rss.sh --policy reserve --exclusive-host` helper:

1. **Swap off:** host swap `/dev/zram0` is active now. Swap must be turned off
   by the operator (not by this protocol record) before exclusive mode is
   eligible.
2. **Single heavy-session lock:** the standalone audit sees `lock_not_held`
   because no launch holds the heavy lock; a real `tools/cap_rss.sh` launch
   acquires the lock and must still pass the remaining gates.
3. **Quiesced/declared baseline:** undeclared processes above the 1 GiB PSS
   threshold must be absent or explicitly declared as baseline via
   `--baseline-pid`; heavy/editor/agent baseline must not be killed.
4. **PSI and memory controller:** `mem_policy` requires the cgroup v2 memory
   controller, readable `memory.current`, and passing PSI gates; fail-closed
   refusal on unknown state.
5. **Memory availability:** with the cap re-derived from the live
   `MemAvailable` under `--policy reserve`, the chosen cap is
   `floor((MemAvailable - 8 GiB)/1 GiB)` (currently 94 GiB), enforced only by
   the cgroup v2 `memory.max` with `memory.swap.max=0` and
   `OOMPolicy=continue`; **no nested `RLIMIT_AS`** is applied by
   `cap_rss.sh --policy reserve` / the cgroup-only contract.

If any gate is unresolved, the launch must refuse before running; no run is
manufactured by this record.

## 4. Continuation protocol (witness-first, cgroup-only, swap-off, prereg/OTS)

1. **New separately registered plan.** Before any launch, create a **new**
   preregistration under
   `research/sealed/reserve3/attempt2/reexecution/continuation-existing-host/`
   (leaving the existing 200G `continuation/preregistration.json` and its `.ots`
   immutable). It must pin the frozen engine/driver/adjudicator/answer
   hash/size (answer text never read), the exact measured safe cap and reserve
   from a fresh audit, `memory.max` cap, `memory.swap.max=0`,
   `OOMPolicy=continue`, cgroup-only contract, wall-clock limits, outcome
   classes (including `no_verdict_resource`), one-run policy, and no
   constructor/verifier/answer change.
2. **OTS anchor.** Stamp the new preregistration and verify `ots info` reports
   the same file hash before launch; pending attestations remain honestly
   pending. This record does not stamp or claim an OTS anchor that was not
   created.
3. **Exclusive-host audit.** Require the operator to turn swap off, quiesce or
   explicitly declare the baseline, and run the native reserve/exclusive audit;
   the measured `max_safe_cap_gb` must be used as the cap, re-derived at launch
   time. If the audit refuses, do not launch.
4. **Witness first.** Run the private ARM p384 witness on the same machine under
   the same cgroup-only stack before the pinned proof; record its actual peak
   and outcome. No witness result is claimed here (not run).
5. **One pinned run.** Run the preserved pinned proof once, sequentially, under
   `tools/cap_rss.sh --policy reserve --exclusive-host ... -- <command>` with
   cgroup v2 `memory.max`, `memory.swap.max=0`, `OOMPolicy=continue`, no nested
   `RLIMIT_AS`, 1 s sampling and per-phase markers. Preserve all logs and
   receipts separately from XCII.773.
6. **Classification.** A resource-limited run without a verdict is
   `no_verdict_resource` / `no verdict: resource limit`, never a mathematical
   refutation, refused verdict or target failure. A verdict, if produced, is
   classified separately and does not retroactively change XCII.773.

## 5. Remaining resource / authorization blocker (honest)

No pinned proof run is performed by this task. On the current snapshot the host
is **not exclusive-host eligible** because swap is active (`swap_on`) and the
heavy-competitor gate fired; a standalone audit also reports `lock_not_held`
until a launch holds the lock. The operator must perform the swap-off,
quiesce/baseline declaration and fresh audit, create and OTS-anchor the new
existing-host preregistration, and authorize the single run. Until those steps
happen, the exact remaining blocker is:

```text
existing-host exclusive continuation: NOT RUN (not authorized in this task;
exclusive-host audit refuse: swap_on, lock_not_held, heavy_competitors;
new existing-host preregistration/OTS not created; XCII.773 preserved)
```

## 6. Better algorithms reduce requirements for all 898 obligations

Memory efficiency is a first-class engineering track, not a reason to weaken
assurance. The bounded-live-state and representation-efficiency programme
(T11.122.3; `src/tools/memory_efficiency/`, report
`research/receipts/t11_123_measurements/memory_efficiency_report.json`) already
measures matched-equivalent reductions on native obligations (shared DAG vs
expanded, naive retention vs `last(v)` liveness, streaming vs retained
certificate replay, shared symbolic substitution, shared-term kernel). These
mechanisms are intended to lower the per-obligation memory requirement for all
898 obligations, including the pinned target and the witness families, so that
future runs fit the existing-host safe budget rather than depending on larger
rentals. That is an engineering expectation supported by the measured native
mechanisms, **not** a claim that any HOL/OCaml emitted proof memory has been
measured or improved, and not a claim that the pinned target will close within
the safe cap. Every obligation still requires the mathematical verdict and
independent adjudication; resource failure is not mathematical failure.
