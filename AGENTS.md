# AGENTS.md — operating rules for Tekmerion

These rules bind the orchestrator and every subagent. They override convenience.

## 1. The orchestrator delegates. It does not do the work itself.

The orchestrator's job is judgement, sequencing, the claim ledger, git, and publishing.
It must **not** spend its context on:

- long builds or proof runs,
- tailing logs or polling processes,
- running test/fix loops,
- bulk edits across many files,
- literature sweeps that a subagent can do and summarise.

If a task can be delegated, it is delegated.

## 2. Exactly one subagent at a time. Always.

Never spawn a second subagent while one is running. Queue the rest in `TODO.md`.
Sequential is the rule even when two tasks look independent.

## 3. Every delegation is self-contained.

A subagent does not see the conversation. Each brief must include:

- absolute repository path and the branch to work on,
- the exact defect or deliverable,
- file paths it may write, and files it must not touch,
- resource limits (disk, RAM, no network, no 20 GB build),
- the commands it must run and report verbatim,
- acceptance criteria and the stop condition.

A brief that lets the agent guess is a bug in the brief.

## 4. No claim without a receipt. No hand-typed numbers.

- Every number in a document is derived from a file, a command output, or a cited source
  stored under `research/receipts/`.
- A subagent must report **actual** command output. "It should pass" is not a report.
- If something cannot be verified, the report says so explicitly.
- Never delete a receipted claim because a reviewer looked at a different document. Cite the
  receipt, name the document difference, and keep the claim. (Current example: the 10.26% and
  Grok lines are in the NeurIPS poster abstract, not in the arXiv paper or leaderboard data.)

## 5. Push to `staging` before and after every delegated task.

- `main` holds only published states.
- Work is committed and pushed to `staging` continuously so nothing is lost.
- Release: `git checkout main && git merge --ff-only staging`, bump the version, tag,
  `cargo publish`, push.
- **Owner directive (2026-12-23):** future pushes go to `main`; the orchestrator handles
  pushes. Subagents do not commit or push.

## 6. Verification on return

When a subagent returns:

1. Confirm the claimed files exist.
2. Re-run the decisive command yourself, or ask the next subagent to, before marking done.
3. Mark `TODO.md` only after that check.
4. If the report and the tree disagree, treat the tree as truth and re-delegate.

## 7. Resource discipline

- `.bench/` is git-ignored. Never commit benchmark artefacts, opam switches, or object files.
- Do not rebuild HOL Light unless a change requires it; reuse with `--skip-hol` when possible.
- Keep at least 3 GB free on the project volume. Stop and report before filling it.
- Each s2n-bignum proof can use ~5 GB RAM. Size parallelism as `RAM_GB / 6`.

### 7a. OOM protection is mandatory, always

Three machine OOM crashes were caused by uncapped proof builds. A verification
project whose own runs take down the host cannot be trusted with a sealed result.
These are hard rules, not guidance.

- **Every** command that can allocate more than a couple of GB — HOL Light proof
  builds, `make` in an s2n-bignum tree, native compilation, full sweeps, cargo
  test over the bench — **must** run through `tools/cap.sh`:

  ```
  tools/cap.sh 16G -- make -j1 HOLDIR=… <target>.correct
  tools/cap.sh 16G -- cargo test --offline
  ```

  The default cap for a single HOL Light proof is **16G** (decision
  `research/decisions/0010-raised-memory-cap-16gb.md`; raised from 12G at the
  explicit request of the repository owner. A proof needs ~5G; 16G leaves
  headroom for OCaml's reserves). Raising it further is a decision recorded in
  the brief that asks for it, never a convenience.
- **Never run two proof builds at once.** `-j1`, one target at a time, always. A
  sweep is sequential even when the tasks look independent.
- **Never run a proof build in the orchestrator's foreground.** Delegate it. If a
  subagent cannot be started, run it capped, one at a time, and stop after one
  target.
- `tools/cap.sh` uses `RLIMIT_AS` via `ulimit -v`, which was verified to bite.
  It caps **one process**, not a tree: every process the command starts inherits
  the limit, so no single process can exceed it, but the aggregate is not
  capped — N processes can consume about N × the limit. cgroups would cap the
  aggregate, but `systemd-run -p MemoryMax=` is **not** an acceptable mechanism
  on this host: it is accepted but not applied (verified — the scope reports
  `MemoryMax=infinity` and a 2 GB allocation succeeds under a 256 M setting).
  The group kill below is the strongest tree-wide stop available here, and it
  is time-based, not memory-based.
- The command runs in its own process group (`setsid`). `--timeout <secs>` is an
  additive option: `tools/cap.sh --timeout 600 16G -- make -j1 … <target>.correct`.
  On expiry the whole group receives TERM and then KILL, not just the leaf. A
  descendant that deliberately calls `setsid` itself leaves the group; common
  build tools do not do this. The existing `tools/cap.sh <MEM> -- <cmd>` form is
  unchanged.
- After the run the wrapper prints one stderr line:
  `cap.sh: group=<pgid> rc=<rc> sampled_group_peak_rss_kb=<n> max_process_vmhwm_kb=<n>`.
  `sampled_group_peak_rss_kb` is a 0.5 s sample of the summed RSS of the group
  (it can miss a shorter peak); `max_process_vmhwm_kb` is the highest
  per-process `VmHWM` seen alive. `/usr/bin/time -v` is absent on this host;
  where present it gives the direct child's maximum only, never tree accounting.
  The group-kill control is `tests/cap_group_kill.sh` (XVI.E3).
- Before any long run, check `free -g` and record it in the receipt. If available
  memory is under 3× the cap, stop and report instead of running (the 16G
  default therefore requires at least 48G available).
- The 3× rule is the default for per-process `RLIMIT_AS` runs and is unchanged.
  For `tools/cap_rss.sh` runs whose sole memory limit is an aggregate cgroup v2
  `memory.max` with `memory.swap.max=0`, the opt-in validated policy
  (`--policy reserve`, decision 0027) replaces the blanket 3× factor with an
  explicit host safety reserve: require `MemAvailable >= cap + reserve`
  (default reserve 8G), a PSI gate, verified cgroup v2 memory controller and
  `memory.current`, and fail-closed refusal on unknown state. It does not claim
  a cgroup caps system-wide memory. `--exclusive-host` additionally requires an
  explicit intent, the single heavy-session lock held, swap off, no competing
  heavy process (1 GiB PSS threshold unless declared baseline), and
  `MemAvailable >= cap + margin`. The 16G proof default is unchanged.
- A cap that fires is a **result**, not a retry: record it as `capped` with the
  limit, and do not silently re-run without it.

### 7b. Evidence blobs stay under 8 MB

No evidence blob committed to git may be larger than **8 MB** (8 MiB =
8,388,608 bytes). This is a hard limit, not guidance.

- Why: Hugging Face rejects any pushed object over 10 MiB that is not in LFS and
  rejects binary files in plain git at all; Gitea's and Hugging Face's HTTP
  proxies return 502/504 on large packs; Bitbucket and GitHub have their own
  size limits. A single 14.2 MiB evidence blob forced a history rewrite of 208
  commits and another rewrite for binary files to publish the HF mirror.
- If an evidence artifact would exceed 8 MB, do not commit it. Store it
  out-of-band and commit only a compressed digest or a reference to it, the way
  large captures are already referenced by digest.
- Before committing evidence, check the staged blob sizes:

  ```
  git ls-files -s -- <paths> | awk '{print $2}' \
    | git cat-file --batch-check='%(objectsize) %(rest)' | sort -rn | head
  ```

  Anything over 8,388,608 bytes is refused at review; the same check applies to
  history when adding a remote.

## 8. Honesty over momentum

- Report blockers plainly: missing model credentials, missing assembler, insufficient disk.
- Negative results are reported next to positive ones; they are never dressed up as wins.
- If no arm can clear the published bar, the answer is "stop", not a reframed null.
- A benchmark result is scoped to its version, model and budget. Never mix revisions or
  attempt counts.

## 9. Stop and escalate

- Kernel disagreement, a sensitivity control that stops firing, a detected contamination, or a
  claimed result that fails reproduction: stop the affected work and record why.
- The trusted base never grows without a decision record.

## 10. The queue

`TODO.md` is the single queue. The orchestrator dispatches one item, waits, verifies, marks it,
and only then dispatches the next. Items are never worked in parallel.

## 11. Rust only — never use Python for work

- This is a Rust project. **Never use Python to run a script, edit a file, build, test,
  measure or verify** — including any existing Python harness or tool that spawns Python.
  If that happens, stop, discard the affected output and report it.
- A version or path check (`python3 -V`, `which python3`) is not needed; you already know
  Python is installed, so don't check. If one happens, log one line in the receipt and
  **CONTINUE**.
- Never edit `.py` files.
- **Sole exception:** read-only execution of the committed frozen gate oracles named in the
  frozen oracle manifest (frozen-oracle parity/gate replays), and only while those oracles
  are still runnable. Frozen oracles are preserved for provenance; they must not be edited,
  and this exception must not be used to create or rely on new Python.
- A subagent brief must state this ban explicitly (and name any permitted frozen-oracle
  replay) and bound every command with a timeout.
- **Delegated agents MUST be launched through `tools/python_free_launch.sh`** (T11.139.15).
  The supervising process establishes the launch-level boundary before the delegated process
  starts: a bubblewrap mount namespace masks every dynamically discovered interpreter
  executable with a read-only `/dev/null` bind, disables further user namespaces, drops
  capabilities (`CapEff`/`CapBnd` zero, `NoNewPrivs=1`), uses a fresh PID namespace and
  `/proc`, isolates the network, hides host control/display IPC sockets, and fails closed if
  the sandbox preflight cannot verify every discovered path is non-executable. The committed
  PATH shim `tools/no-python-shim/` is a secondary defence-in-depth measure, not the boundary
  (absolute paths bypass PATH). Verify with `bash tools/python_free_launch_selftest.sh`.
  Publication (`hf`) and the orchestrator-only frozen official evaluator (decision 0043) run
  outside the delegated sandbox in the supervising process. `tools/cap.sh` works inside or
  outside the wrapper; `tools/cap_rss.sh` (host `systemd-run --user` cgroup scopes) must run
  in the supervising process around the wrapper because host systemd IPC is masked inside.
  A delegated process must not try
  to undo or escape the boundary; attempted interpreter probes inside the sandbox are expected
  negative controls (log each attempt line in the receipt and continue).

## 12. TODO Completion and Priority Directive (standing)

This directive is a standing rule for every orchestrator and subagent.

- `TODO.md` remains the single queue and every open item's acceptance conditions remain
  binding. Rigid chronological execution is abandoned: select the next item by
  **mathematical leverage and genuine dependencies**, not by "closest to closing".
- Foundational mathematical research spanning multiple sessions without an immediate
  scoreboard gain is permitted and expected; it is reported as research in progress
  (see §13.4), not rejected for lacking an immediate scoreboard gain.
- Work one item at a time, completing it before moving on; do not work items in parallel.
- Before starting an item, restate and write down its acceptance criteria.
- First check whether later work already satisfies an item. If it does, close it with an
  evidence link, or record it as **superseded** with the reason.
- Complete items through **production wiring + tests** (decision 0036). A standalone module
  or diagnostic does **not** count as completion.
- Close an item only when **every** acceptance criterion is met with a receipt in the same
  commit. Never weaken a criterion to close an item.
- If an item is blocked by something later in the list, **pull that blocking item forward**,
  complete or unblock it, then return to the original item.
- If an item is blocked by a user decision or hardware, mark it **blocked** with the exact
  need and continue to the next unblocked item.
- Do not add new `TODO.md` items unless an open item needs them.
- Do not spend the sealed reserve or change the trust guard without asking.
- Do not refreeze after each item. Batch emitter changes and refreeze **once per group**.
- After each group (T11.118, T11.120, ...) report what was closed, superseded, or blocked,
  and report coverage changes with **strict** and **clean-provenance** counts separately.
- Push to `main` (orchestrator handles pushes; subagents do not commit or push). Keep
  `README.md` and the documentation updated alongside the work.
- Before any heavy run, record `free -g` and apply rule 7a (memory check/preflight).

## 13. Mission, authority and capability governance (standing)

This section binds the orchestrator and every subagent together with §12.

### 13.1 Mission

Build a deterministic mathematical engine capable of independently constructing valid
proofs for unfamiliar machine code, without human or AI-agent intervention during
construction, ultimately generating the successor to s2n-bignum. The development agent
builds mathematical intelligence into Tekmerion and must **never substitute its own
intelligence for that of the engine**.

### 13.2 Development discipline

- Begin with the current authoritative evaluation results.
- Identify the mathematical limitation whose resolution offers the greatest general
  increase in engine capability.
- Investigate implementation, constraints and evidence.
- Develop general mechanisms and integrate them into the production path.
- Evaluate under unchanged specifications, proof-access restrictions and resource
  budgets.
- Preserve all correctness and regression guarantees.

### 13.3 Authority

The agent may propose constructions, algorithms and implementation changes; it may
**not independently certify its own success**. Mathematical validity is decided by the
trusted proof checker; capability is decided by the independent evaluator;
generalisation is decided by unseen populations. The authoritative evaluator, the blind
corpus, the expected mathematical specifications and the admission policies must remain
outside the development agent's modification authority.

### 13.4 Progress

- Implementation volume, documentation, receipts, prototypes and named blockers are
  **not** evidence of increased capability.
- Research not yet improving evaluated capability is reported as **research in progress**.
- Prefer general mathematical advances over routine-specific solutions and easy
  benchmark victories.
- A failed experiment is knowledge, but not a newly established capability.
- Do not weaken specifications, add routine-specific shortcuts, consult prohibited
  proofs, manipulate evaluation conditions, or redefine success.
- The objective is not to make the scoreboard pass; build an engine whose capabilities
  make the scoreboard pass naturally.

### 13.5 Evaluation populations

Three populations are distinguished:

- **development corpus** — the development agent has full access;
- **regression corpus** — read-only for the agent; preserve established capabilities,
  including that every accepted row still checks (currently 279);
- **blind corpus** — no agent access; periodically refreshed with fresh routines,
  incorrect implementations and unseen combinations.

### 13.6 Priority

Rigid chronological execution is abandoned, but the existing `TODO.md` and its
acceptance conditions remain binding. Select work by mathematical leverage and genuine
dependencies, not by "closest to closing"; allow foundational research spanning multiple
sessions without immediate scoreboard gain.
