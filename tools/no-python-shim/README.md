# Execution-level Python prevention (T11.139.9, T11.139.15)

Tekmerion is a Rust project and AGENTS.md rule 11 forbids executing Python except
for the documented read-only frozen-gate-oracle replay (and, for the supervising
orchestrator only, the isolated official evaluator under decision 0043).

## Launch-level boundary (T11.139.15) — mandatory for delegated agents

Delegated agents MUST be launched through the launch-level wrapper:

```
tools/python_free_launch.sh -- <command> [args...]
```

The wrapper establishes the execution boundary in the supervising process
BEFORE launching the delegated command, using bubblewrap (`bwrap`):

- it dynamically discovers interpreter executables at launch (`fd` over all
  real top-level filesystems, plus `/bin` and `/usr/local/bin` aliases) and
  masks every resolved target with a read-only `/dev/null` bind mount;
- it fails closed if `bwrap`/`fd` is missing, discovery fails, a candidate
  cannot be resolved, or a preflight inside the sandbox finds any discovered
  path still executable;
- it grants no capabilities and sets `NoNewPrivs=1`, uses a fresh PID namespace
  and `/proc`, disables and asserts disabled further user namespaces, isolates
  the network namespace, and hides host control/display IPC sockets (Docker,
  user/system systemd, D-Bus, libvirt, SSH-local, polkit, Tailscale, X11,
  Wayland);
- it is not undoable by the delegated process (verified unmount/mount/unshare/
  nested-bwrap/systemd-run/docker probes are refused), and it leaves the
  outside host filesystem untouched.
- `tools/cap.sh` (per-process RLIMIT_AS) works both inside and outside the
  wrapper. `tools/cap_rss.sh` uses host `systemd-run --user` scopes, which the
  sandbox intentionally masks; it refuses cleanly inside (rc=3) and must run in
  the supervising process around the wrapper:
  `tools/cap_rss.sh <MEM> -- tools/python_free_launch.sh -- <command>`
  (verified).

The PATH shim below is a **secondary defence-in-depth measure, not the
boundary**: absolute interpreter paths bypass a PATH shim, and only the
launch-level mount masking covers them. Publication (`hf`) and the
orchestrator-only frozen official evaluator run outside the sandbox in the
supervising process.

Verify the boundary:

```
bash tools/python_free_launch_selftest.sh
bash tools/no-python-shim/selftest.sh
```

Receipt: `research/receipts/t11_139_launch_python_sandbox.md` (discovered
interpreter paths, negative controls, `cap.sh`/Rust/OCaml/HOL evidence and
honest limits).

## PATH shim (T11.139.9, secondary defence)

This directory is a committed PATH shim that refuses **before any interpreter
starts**:

```
export PATH="/mnt/1tb_kingston/Tekmerion/tools/no-python-shim:$PATH"
```

Every shim (`python`, `python3`, `python3.14`) prints a `no-python-shim:` line
on stderr and exits **126**. Delegated agents should additionally export this
PATH for their whole session (or prefix each shell invocation) so an accidental
interpreter call fails closed instead of running.

Run the selftest:

```
bash tools/no-python-shim/selftest.sh
```

## Legitimate tools are not broken

The shim directory contains only the three interpreter names. It deliberately
does not shadow `hf` or `git-xet`:

- `git-xet` is an ELF executable (`/home/one/.local/bin/git-xet`), unaffected.
- `hf` is a pipx console script whose shebang names its own venv interpreter
  by absolute path (`/home/one/.local/share/pipx/venvs/huggingface-hub/bin/python`),
  not `/usr/bin/env`, so it does not resolve through PATH and keeps working with
  the shim first.

If a future tool legitimately needs the interpreter for a permitted frozen-oracle
replay, remove the shim directory from PATH for that single invocation only and
record the reason/stamp in the receipt; do not weaken this directory.
