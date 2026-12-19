# 0026 — cgroup-only memory enforcement, canonical resource outcome label, and resource-corrected continuation

- **Status:** Accepted (repository-owner review brief for T11.121.1 /
  T11.121.2, 2026-12-19)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>`
- **Decision record:** `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md`
- **Related decisions:**
  - `research/decisions/0010-raised-memory-cap-16gb.md` (normal 16G
    `RLIMIT_AS` maximum; unchanged for normal `cap.sh` invocations)
  - `research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md`
    (cgroup v2 `cap_rss.sh`, `MemorySwapMax=0`, `OOMPolicy=continue`)
  - `research/decisions/0025-attempt2-final-memory-cap.md` (per-run 28G
    maximum and 23G final cap; historical run preserved)
- **Tasks:** T11.121.1 (resource-corrected continuation preregistration and
  audit), T11.121.2 (correct resource enforcement and outcome labels);
  T11.121.3 is linked as the diagnostic/remediation path if resources still
  exhaust.
- **Machine-readable authorization lines (parsed by `tools/cap_rss.sh`, per-run
  scope: T11.121.1 continuation only):**

```text
authorized-max-gb: 200
authorized-hard-max-gb: 200
```

## Context

XCII.773 ran the one final memory-limited attempt-2 kernel re-execution under
a 23G cgroup v2 `memory.max` **and** a 23G `RLIMIT_AS` (outer/capture/inner
`tools/cap.sh --cap 23G`). The cgroup cap **did not fire**
(`memory.events.max=0`, `oom=0`, `oom_kill=0`; `memory.peak_bytes=24,507,756,544`
< `memory.max=24,696,061,952`), while the OCaml kernel aborted with
`Fatal error: allocation failure during minor GC` (rc=134) at
`VmHWM=23,852,224` kB. The binding limit was the address-space ceiling, not
the cgroup physical-memory limit. The run reached no verdict and was recorded
with `status: "no verdict: resource limit"` and `outcome_class: "failed"`.

The review asks for two corrections:

1. When `tools/cap_rss.sh` is in charge, the cgroup v2 `memory.max`
   (`memory.swap.max=0`) must be the **sole** memory limit. No nested
   `tools/cap.sh` may apply `ulimit -v` / `RLIMIT_AS`, while the single
   heavy-session lock, the 3x availability preflight, the timeout/group-kill
   and fail-closed checks are retained. Normal `cap.sh` calls must keep their
   existing `RLIMIT_AS` behaviour.
2. A resource-limited run that reaches no verdict must be labelled
   `no_verdict_resource` (not `failed` / refused), consistently in
   run-results and future ledgers, while preserving the original XCII.773
   evidence.

The review also asks for a separately preregistered resource-corrected
continuation (T11.121.1) with a hardware/credential audit.

## Decision

### 1. Cgroup-only memory enforcement when `cap_rss.sh` is in charge

- `tools/cap_rss.sh` standalone re-execs itself through
  `tools/cap.sh --no-rlimit <RSS_MEM> -- ...`. The outer `cap.sh` still
  supplies the single-heavy-session lock, the 3x memory-availability preflight
  against `<RSS_MEM>`, the process-group isolation and the wall-clock
  timeout/group kill, but it applies **no** `ulimit -v` / `RLIMIT_AS`.
- Inside the verified cgroup scope, `cap_rss.sh` exports the documented
  inherited environment contract:
  - `TEKMERION_CAP_CGROUP_ONLY=1`
  - `TEKMERION_CAP_CGROUP_REPO=<repository root>`
  - `TEKMERION_CAP_CGROUP_OWNER_PID=<inner shell PID, an ancestor>`
- `tools/cap.sh` enters cgroup-only mode only when `--no-rlimit` is passed
  explicitly, or when the inherited contract has marker `1`, a matching
  repository, and a live owner PID that is an ancestor of the `cap.sh`
  process. In that mode it skips the RLIMIT sanity probe and the child
  `ulimit -v`, reports `rlimit_as=disabled`, and keeps lock/preflight/timeout
  unchanged. This covers nested `cap.sh` calls inside the captured command
  (for example the historical sealed capture driver's build steps and cold
  kernel).
- Normal `tools/cap.sh` invocations without `--no-rlimit` and without a valid
  inherited contract keep `RLIMIT_AS` exactly as before.
- `cap_rss.sh --as-cap` remains accepted and validated for backwards
  compatibility but no longer applies an `RLIMIT_AS` limit; the cgroup
  `memory.max` is the only memory limit. If `cap_rss.sh` is nested under a
  normal `cap.sh` that already applied `RLIMIT_AS`, that inherited hard limit
  cannot be removed; `cap_rss.sh` warns and recommends standalone invocation
  (or `cap.sh --no-rlimit`).
- All existing fail-closed checks remain: invalid/over-limit caps, missing or
  malformed authorization decisions, missing `systemd-run`/cgroup v2,
  mismatched `memory.max` or non-zero `memory.swap.max`, unreadable
  `memory.current` and unwritable RSS logs refuse before the command.

### 2. Canonical outcome label `no_verdict_resource`

- A run limited by resources that produces no verdict is recorded with
  outcome class **`no_verdict_resource`**, not `failed` and not `refused`.
  The human status remains `no verdict: resource limit`.
- The XCII.773 final run-result
  (`research/sealed/reserve3/attempt2/reexecution/final/run-result.json`)
  receives an `outcome_label_erratum` recording the previous value `failed`,
  the original run-result SHA-256
  `fb04b896ce0542f95e7ad34a344a06d56e23ea2cef0a3b13f72d05697fbae173`, and the
  canonical value `no_verdict_resource`. Original logs/transcripts, the
  OTS-anchored final preregistration and the historical XCII.773 receipt are
  not modified. `outcome.kernel_verdict` remains the literal process
  termination value `failed`.
- Future run-results and any spend/attempt ledger entry that records a
  resource-limited run without a verdict use `no_verdict_resource` as the
  outcome class.

### 3. Resource-corrected continuation (T11.121.1)

- `tools/cap_rss.sh` keeps its 16G normal maximum and 28G default hard
  ceiling. A decision record may raise the hard ceiling only with an explicit
  `authorized-hard-max-gb: <H>` line (28 < H <= 512); decision 0026's line
  `authorized-hard-max-gb: 200` authorizes the continuation's 200G cgroup cap
  only when passed as `--decision research/decisions/0026-...md` together with
  `authorized-max-gb: 200`. Malformed/above-absolute lines remain refused.
- The continuation is a **separate** preregistered investigation under
  `research/sealed/reserve3/attempt2/reexecution/continuation/`, OTS-anchored
  before any run; the original XCII.773 result is preserved separately.
- It freezes the exact frozen engine/driver/adjudicator/answer
  `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`
  (hash/size only; answer text never read), statement/artifact/dependencies
  and sealed knowledge restrictions; **cgroup v2 only** memory enforcement
  (nominal 200G `memory.max`, `memory.swap.max=0`, no nested `cap.sh`
  RLIMIT via the cgroup-only contract); host requirements, several-hour wall
  time, 1 s RSS/PSS/virtual/cgroup/GC/allocation-rate measurement, per-phase
  markers (simulation / bridge arithmetic / final justification), GC defaults
  first (optional separately preregistered lower `OCAMLRUNPARAM` `o` run),
  private p384 witness on the same machine first, outcome classes including
  `no_verdict_resource`, and the exact termination/measurement protocol.
- Hardware gate: a 200G cgroup cap cannot run on a 128 GiB host. Under the
  unchanged 3x availability preflight, a 200G cap requires
  `MemAvailable >= 600 GiB` (`3 x 200G`); a host with ~256+ GiB total would
  additionally require an explicitly recorded owner decision for a
  dedicated-host headroom rule, and a new OTS-anchored preregistration update
  before launch. A 128 GiB host could only run a lower cap and is not used
  for the frozen 200G continuation. No host that fails 3x/headroom is used.
- If resources still exhaust, the continuation report links to T11.121.3
  (per-phase/premium memory diagnosis and evidence-driven remediation) and
  does not treat resource exhaustion as mathematical refutation.

### 4. Environment audit and blocker at decision time

The environment audit (receipt XCII.775) records the exact blocker honestly:

- Host total RAM is 125 GiB (`MemTotal: 131564140 kB` /
  `134,721,679,360` B), `free -g` available ~66 GiB at audit time; this is
  below the 128 GiB minimum, cannot hold a 200G cap, and even the old 23G cap
  needs 69G available under the 3x rule.
- No cloud/rental CLI (`aws`, `gcloud`, `az`, `hcloud`, `doctl`, `vultr`,
  `linode-cli`, `oci`, `terraform`, `pulumi`, etc.) is installed, and no
  provider credentials/tokens are present in the environment. Network reachability
  does not provision a machine.
- Nothing is purchased or rented without explicit authorization/credentials.
  The continuation is therefore **not executed** in T11.121.1; only its
  OTS-anchored preregistration and the audit/blocker are produced.

## What did not change

- Normal `tools/cap.sh` behaviour and the AGENTS.md §7a 16G default rule are
  unchanged.
- No default `cap_rss.sh` cap changed (still 6G; 16G normal maximum; 28G hard
  maximum with per-run authorization decision).
- No OTS-anchored preregistration, original log/transcript, `TODO.md`,
  `src/**`, `Cargo.*`, frozen artifact, answer text, proof path, or
  coverage/evidence/reserve ledger was modified.
- Proof exposure stays locked at 0 lines; no answer text was read or printed.

## Verification

Reported in `research/receipts/xcii775-resource-corrected-continuation-prereg.md`:
`tests/test_cap_rss.py` (nested no-RLIMIT and cgroup-OOM tests, normal
`cap.sh` RLIMIT test, fail-closed preflight/limits), `tests/test_rss_sampler.py`,
outcome-label tests, `tests/mem_guard.sh`, `tests/cap_preflight.sh`,
`tests/cap_defaults.sh`, the environment audit, the continuation
preregistration SHA-256/OTS `ots info` output, and the proof-access status.
