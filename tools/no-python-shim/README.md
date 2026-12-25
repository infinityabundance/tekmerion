# Execution-level Python prevention shim (T11.139.9)

Tekmerion is a Rust project and AGENTS.md rule 11 forbids executing Python except
for the documented read-only frozen-gate-oracle replay. This directory is a
committed PATH shim that refuses **before any interpreter starts**:

```
export PATH="/mnt/1tb_kingston/Tekmerion/tools/no-python-shim:$PATH"
```

Every shim (`python`, `python3`, `python3.14`) prints a `no-python-shim:` line
on stderr and exits **126**. Delegated agents should export this PATH for their
whole session (or prefix each shell invocation) so an accidental interpreter
call fails closed instead of running.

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
