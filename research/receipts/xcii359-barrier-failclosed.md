# XCII.359 — sealing the read barrier's log and digest pin (fail closed)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `58592f5`
- **Ticket:** T11.57.1.4 (from the XCII.356/357 reviews): *make the barrier log's creation a
  precondition of execution, and make the `bwrap` digest pin mandatory for a registered run.*
- **Scope:** `tools/sealed_readbarrier.sh` (modified), `tools/barrier_selfcheck.sh` (new,
  reproducibility harness), this receipt. No build, no capture, no sealed target.

## 1. The defect

`tools/sealed_readbarrier.sh` ran under `set -u` only. The two Python heredocs that wrote the JSON
barrier log (before the command) and updated it (after) were not guarded, and their exit status was
never tested. Consequences:

1. A logging failure could be followed by the command executing anyway, or by a zero exit.
2. The `TEKMERION_BWRAP_SHA256` pin was optional: unset meant "no pin", so a registered run could
   execute an unverified `bwrap`.
3. The post-run log update could be swallowed; the recorded `exit_status` was not guaranteed to be
   the command's real status.

## 2. The change

`tools/sealed_readbarrier.sh` now runs under `set -eu` plus explicit checks:

- **Log is a precondition.** The wrapper `mkdir -p`s the log directory, writes the JSON record, and
  re-parses the file *before* the command. Any failure exits **4** and the command is not run
  (`mkdir` failure, unparseable JSON, or a Python error).
- **`--registered` makes the pin mandatory.** In `--registered` mode `TEKMERION_BWRAP_SHA256` must be
  set and must equal the `sha256sum` of the resolved `bwrap`; otherwise exit **3** and the command is
  not run. Without `--registered` the pin stays optional, but a set-and-mismatched pin still exits 3.
- **Outcome is not swallowed.** The command is invoked inside `if "$BWRAP" "${args[@]}"; then rc=0;
  else rc=$?; fi`, so `set -e` cannot abort before the log is updated. The log is then updated with
  the real `exit_status`; if that update fails the wrapper exits non-zero (the command's own code if
  it was non-zero, else 4), and the script passes the command's status through on success.
- The log now carries `launched_utc` alongside `utc` (configuration time) and `exit_status` (outcome),
  keys sorted, newline-terminated, matching the previous style.
- The header comment documents `--registered` and the precondition semantics.

Exit codes: command status; **2** bad arguments / deny–allow overlap; **3** `bwrap` unavailable or
digest required/pinned and wrong; **4** barrier log cannot be created, parsed, or updated.

The optional `tools/barrier_selfcheck.sh` reproduces all nine controls below; it only writes fixtures
under `/tmp` and runs no build.

## 3. Verified controls (verbatim, from `bash tools/barrier_selfcheck.sh`)

Host: `/usr/bin/bwrap`, `sha256 = 54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0`
(recomputed), `TEKMERION_BWRAP_SHA256` unset in the environment.

```
bwrap: /usr/bin/bwrap
bwrap sha256: 54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0
TEKMERION_BWRAP_SHA256 in env: <unset>

=== 1. log required (no --log) -> expect 2 ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname -- cat /etc/hostname
sealed_readbarrier: --log is required (a run without a barrier log is void)
rc=2

=== 2. allowed read succeeds -> expect 0 + exit_status 0 ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --log /tmp/rb1.log -- cat /etc/hostname
vanir
rc=0
--- /tmp/rb1.log ---
{
 "allow": [
  "/etc/hostname"
 ],
 "allow_rw": [],
 "barrier": "bubblewrap",
 "bwrap": "/usr/bin/bwrap",
 "bwrap_sha256": "54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0",
 "command": "cat /etc/hostname",
 "cwd": "/tmp",
 "deny": [],
 "exit_status": 0,
 "launched_utc": "2026-12-08T02:48:56Z",
 "utc": "2026-12-08T02:48:56Z"
}
exit_status = 0
keys = ['allow', 'allow_rw', 'barrier', 'bwrap', 'bwrap_sha256', 'command', 'cwd', 'deny', 'exit_status', 'launched_utc', 'utc']

=== 3. denied read refused -> expect non-zero recorded ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --deny /tmp/secret.txt --log /tmp/rb2.log -- cat /tmp/secret.txt
cat: /tmp/secret.txt: Permission denied
rc=1
--- /tmp/rb2.log ---
{
 "allow": [
  "/etc/hostname"
 ],
 "allow_rw": [],
 "barrier": "bubblewrap",
 "bwrap": "/usr/bin/bwrap",
 "bwrap_sha256": "54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0",
 "command": "cat /tmp/secret.txt",
 "cwd": "/tmp",
 "deny": [
  "/tmp/secret.txt"
 ],
 "exit_status": 1,
 "launched_utc": "2026-12-08T02:48:56Z",
 "utc": "2026-12-08T02:48:56Z"
}
exit_status = 1

=== 4. allow inside deny -> expect 2 ===
$ tools/sealed_readbarrier.sh --allow /tmp/secret.txt --deny /tmp --log /tmp/rb3.log -- true
sealed_readbarrier: allow path /tmp/secret.txt is inside deny path /tmp
rc=2

=== 5. --registered with wrong pin -> expect 3, command not run ===
$ TEKMERION_BWRAP_SHA256=deadbeef tools/sealed_readbarrier.sh --registered --allow /etc/hostname --log /tmp/rb4.log -- cat /etc/hostname
sealed_readbarrier: bwrap digest 54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0 does not match the required deadbeef
rc=3

=== 6. --registered with no pin -> expect 3 ===
$ env -u TEKMERION_BWRAP_SHA256 tools/sealed_readbarrier.sh --registered --allow /etc/hostname --log /tmp/rb5.log -- cat /etc/hostname
sealed_readbarrier: --registered requires TEKMERION_BWRAP_SHA256 (bwrap digest is 54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0)
rc=3

=== 7. --registered with correct pin -> expect 0 ===
$ TEKMERION_BWRAP_SHA256=54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0 tools/sealed_readbarrier.sh --registered --allow /etc/hostname --log /tmp/rb6.log -- cat /etc/hostname
vanir
rc=0

=== 8. logging failure aborts before exec -> expect non-zero, marker absent ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --log /proc/nonexistent/x.log -- sh -c 'touch /tmp/SHOULD_NOT_EXIST'
mkdir: cannot create directory ‘/proc/nonexistent’: No such file or directory
sealed_readbarrier: cannot create barrier log directory /proc/nonexistent (command not run)
rc=4
marker absent: /tmp/SHOULD_NOT_EXIST does not exist (command did not run)

=== 9. read-write workdir still works -> expect 0 + 'hi' ===
$ tools/sealed_readbarrier.sh --allow-rw /tmp/rbwork --log /tmp/rb7.log -- sh -c 'echo hi > /tmp/rbwork/x && cat /tmp/rbwork/x'
hi
rc=0

=== bash -n ===
bash -n rc=0
```

All nine controls behave as required: log-required 2, allowed read 0 with `exit_status: 0`, denied
read non-zero with `exit_status: 1`, allow-inside-deny 2, `--registered` wrong/absent pin 3 with the
command not run, `--registered` correct pin 0, logging failure 4 with the marker absent (command not
run), and read-write workdir 0. `bash -n` returns 0.

## 4. Working-tree state

```
$ git --no-optional-locks status --short
 M tools/sealed_readbarrier.sh
?? tools/barrier_selfcheck.sh
```

Only the in-scope files changed. The receipt is added on top of this.

## 5. What is still NOT covered

- **Manifest-derived allow/deny set (T11.57.1.5).** The wrapper enforces the `--allow`/`--deny` set
  the *caller* supplies. It does not derive that set from an independently validated dependency
  manifest; a caller can still pass a too-broad allow set. This is XCII.356 reviewed open item and is
  tracked as T11.57.1.5.
- **Per-open trace unavailable.** `strace`/`ptrace` is not installed on this host, so the log records
  the *reachable set*, not every `open`. This receipt does not add a syscall trace.
- **Post-run update failure is implemented but not independently exercised by these nine controls.**
  Controls 1–9 exercise the pre-run log precondition (control 8) and the recorded outcome (2, 3); the
  code path that exits non-zero when the *post-run* JSON update fails is present but not separately
  forced, because it requires making an already-written log unwritable mid-run without injecting a
  fault.
- **Process-level, not host-level.** A root process outside the namespace can still read anything.
