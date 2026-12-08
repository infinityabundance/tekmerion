# XCII.361 — a validated barrier manifest, minimal system mounts, network-isolation negative controls

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `5ae2a42`
- **Ticket:** T11.57.1.5 (from the XCII.356/357 reviews): *derive the barrier's allow / allow-rw /
  deny set from an independently validated manifest, minimise the system mounts, and prove the
  network namespace is actually dropped rather than merely requested.*
- **Scope:** `tools/sealed_readbarrier.sh` (modified), `tools/barrier_selfcheck.sh` (modified),
  `tools/validate_barrier_manifest.py` (new), `research/sealed/barrier-manifest.example.json` (new),
  `research/sealed/barrier-manifest.md` (new), this receipt. No build, no cargo, no HOL, no proof
  build, no sealed target read or probed.

## 1. The defects

1. The wrapper enforced the `--allow` / `--allow-rw` / `--deny` set that the *caller* supplied, ad
   hoc. There was no schema-checked, hashed description of the set, so the set could be passed
   inconsistently or with an unnoticed overlap in one direction only.
2. The overlap check was one-way: an allow path inside a deny path was refused, but a deny path
   inside an allow path was not, so a deny could be silently shadowed by a broader allow.
3. The system mount set was fixed at `/usr /bin /lib /lib64 /etc` with no way to drop `/etc`, and the
   exact set was not recorded in the log.
4. The isolation claim (`--unshare-all`) was asserted but not exercised by a negative control: nothing
   proved that egress and DNS actually fail inside the barrier (nor that an allowed read still works,
   which is what makes the failures non-vacuous).

## 2. The change

### Deliverable A — a validated barrier manifest

- New `tools/validate_barrier_manifest.py` (standard library only; importable and runnable). It is
  fail-closed: missing file, unreadable file, invalid UTF-8, invalid JSON, non-object, unknown key,
  non-list collection, non-string element, non-absolute path, empty allow set, and overlap in
  **either** direction are all refusals with exit status 2. Paths are canonicalised with non-strict
  `realpath` (equivalent to `realpath -m`) before the overlap test, so the test is on the paths that
  will actually be mounted. `note` and `run_id` are the only keys permitted beyond the three
  collections and are ignored for enforcement.
- `tools/sealed_readbarrier.sh` gains `--manifest <json>`. The three sets are decoded from the
  validator's NUL-delimited, canonicalised output, including the SHA-256 of the exact bytes that were
  parsed (single read, so the digest cannot diverge from the validated set).
- `--manifest` may not be combined with `--allow` / `--allow-rw` / `--deny`; that mix exits 2, so
  there is exactly one authoritative source.
- The overlap check is now two-way for the ad-hoc path as well (an allow inside a deny, and a deny
  inside an allow).
- The barrier log records `manifest` (resolved absolute path, or `null`) and `manifest_sha256`
  (or `null`) in addition to the existing fields.
- Committed schema documentation in `research/sealed/barrier-manifest.md` and a schema-valid example
  in `research/sealed/barrier-manifest.example.json`.

### Deliverable B — minimal system mounts

- `--minimal-system` binds only `/usr /bin /lib /lib64` and drops `/etc`. The default is unchanged
  (still binds `/etc`).
- The log records the exact system binds as a sorted `system_binds` field.
- Tradeoff documented: commands that read `/etc/passwd` (user lookup) or `/etc/resolv.conf` (DNS) may
  fail under `--minimal-system`.

### Deliverable C — network-isolation negative controls

`tools/barrier_selfcheck.sh` now also runs:

- **C0** — `--print-args` prints the exact bwrap argv; the selfcheck asserts it contains
  `--unshare-all` (which implies `--unshare-net`).
- **C1** — an outbound `connect(('1.1.1.1',53))` inside the barrier must fail.
- **C2** — `socket.gethostbyname('example.com')` inside the barrier must fail.
- **C3** — an allowed read inside the same barrier must succeed, so C1/C2 are not vacuous.

`--print-args` is a new non-running inspection flag: it prints the shell-quoted bwrap argv and exits 0
before the log is created.

## 3. Verified commands (verbatim)

### 3.1 `bash -n`

```
$ bash -n tools/sealed_readbarrier.sh; echo "sealed_readbarrier bash -n rc=$?"; bash -n tools/barrier_selfcheck.sh; echo "barrier_selfcheck bash -n rc=$?"
sealed_readbarrier bash -n rc=0
barrier_selfcheck bash -n rc=0
```

### 3.2 Example manifest validates

```
$ python3 tools/validate_barrier_manifest.py research/sealed/barrier-manifest.example.json; echo "validator rc=$?"
OK
validator rc=0
```

### 3.3 Negative validator controls (each must be rc 2)

Fixtures written to `/tmp`:

```
$ printf '%s' '{"allow":["/tmp"],"deny":["/tmp/x"],"bogus":1}' > /tmp/man-bogus.json
$ printf '%s' '{"allow":["tmp"]}' > /tmp/man-relative.json
$ printf '%s' '{"allow":["/tmp"],"deny":["/tmp/x"]}' > /tmp/man-denyinside.json
```

```
--- missing file ---
validate_barrier_manifest: refused: manifest file not found: /tmp/does-not-exist-manifest.json
rc=2
--- unknown key ---
validate_barrier_manifest: refused: unknown key(s): bogus
rc=2
--- relative path ---
validate_barrier_manifest: refused: allow[0] = 'tmp' is not an absolute path (must start with '/')
rc=2
--- deny inside allow ---
validate_barrier_manifest: refused: deny path /tmp/x is inside allow path /tmp
rc=2
```

The fourth case is the reverse-direction overlap that the old script did not check; it is now
refused. The same reverse direction is enforced for ad-hoc sets:

```
$ tools/sealed_readbarrier.sh --allow /tmp --deny /tmp/secret.txt --log /tmp/rb-rev.log -- true; echo "rc=$?"
sealed_readbarrier: deny path /tmp/secret.txt is inside allow path /tmp
rc=2
```

### 3.4 A run driven purely by `--manifest`

```
$ printf 'ALLOWED\n' > /tmp/rbtest-allowed.txt; printf 'SECRET\n' > /tmp/rbtest-denied.txt
$ printf '%s' '{"allow":["/tmp/rbtest-allowed.txt"],"allow_rw":[],"deny":["/tmp/rbtest-denied.txt"]}' > /tmp/man-run.json
--- allowed read (manifest) ---
ALLOWED
rc=0
--- denied read (manifest) ---
cat: /tmp/rbtest-denied.txt: Permission denied
rc=1
--- log ---
{
 "allow": [
  "/tmp/rbtest-allowed.txt"
 ],
 "allow_rw": [],
 "barrier": "bubblewrap",
 "bwrap": "/usr/bin/bwrap",
 "bwrap_sha256": "54e8408bd5b325c17926dd2c2420e6f28086286fd5bf99b397f9b681be3dada0",
 "command": "cat /tmp/rbtest-allowed.txt",
 "cwd": "/tmp",
 "deny": [
  "/tmp/rbtest-denied.txt"
 ],
 "exit_status": 0,
 "launched_utc": "2026-12-08T03:02:28Z",
 "manifest": "/tmp/man-run.json",
 "manifest_sha256": "a0057ac850489b297b337924effcb82e6f0c8bd2a3e940e796d816fbf90147a4",
 "system_binds": [
  "/bin",
  "/etc",
  "/lib",
  "/lib64",
  "/usr"
 ],
 "utc": "2026-12-08T03:02:28Z"
}
```

The log binds the manifest by resolved path and SHA-256. The denied read is refused
(`Permission denied`, rc 1) because the deny path is overwritten with `/dev/null` inside the tmpfs
`/tmp`, which is mounted `nodev`.

### 3.5 Mixing `--manifest` with `--allow`

```
$ tools/sealed_readbarrier.sh --manifest /tmp/man-run.json --allow /etc/hostname --log /tmp/rb-mix.log -- true; echo "rc=$?"
sealed_readbarrier: --manifest cannot be combined with --allow/--allow-rw/--deny (one authoritative source)
rc=2
```

### 3.6 `--minimal-system`

```
$ tools/sealed_readbarrier.sh --minimal-system --allow /etc/hostname --log /tmp/rb-min.log -- cat /etc/hostname; echo "rc=$?"
vanir
rc=0
--- system_binds ---
system_binds = ['/bin', '/lib', '/lib64', '/usr']
manifest = None
```

The allowed read still succeeds and `system_binds` drops `/etc` from the default set.

### 3.7 Full `tools/barrier_selfcheck.sh` (nine original controls plus C0–C3)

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
 "launched_utc": "2026-12-08T03:02:39Z",
 "manifest": null,
 "manifest_sha256": null,
 "system_binds": [
  "/bin",
  "/etc",
  "/lib",
  "/lib64",
  "/usr"
 ],
 "utc": "2026-12-08T03:02:39Z"
}
exit_status = 0
keys = ['allow', 'allow_rw', 'barrier', 'bwrap', 'bwrap_sha256', 'command', 'cwd', 'deny', 'exit_status', 'launched_utc', 'manifest', 'manifest_sha256', 'system_binds', 'utc']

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
 "launched_utc": "2026-12-08T03:02:39Z",
 "manifest": null,
 "manifest_sha256": null,
 "system_binds": [
  "/bin",
  "/etc",
  "/lib",
  "/lib64",
  "/usr"
 ],
 "utc": "2026-12-08T03:02:39Z"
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

=== C0. bwrap args contain --unshare-all (implies --unshare-net) ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --log /tmp/rbC0.log --print-args -- true
rc=0
bwrap args: --unshare-all --die-with-parent --cap-drop ALL --proc /proc --dev /dev --tmpfs /tmp --ro-bind /usr /usr --ro-bind /bin /bin --ro-bind /lib /lib --ro-bind /lib64 /lib64 --ro-bind /etc /etc --ro-bind /etc/hostname /etc/hostname --chdir /tmp -- true
OK: --unshare-all present in bwrap args (it implies --unshare-net)

=== C1. outbound connect is blocked inside the barrier -> expect non-zero ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --log /tmp/rbC1.log -- python3 -c "import socket; s=socket.socket(); s.settimeout(3); s.connect(('1.1.1.1',53))"
Traceback (most recent call last):
  File "<string>", line 1, in <module>
    import socket; s=socket.socket(); s.settimeout(3); s.connect(('1.1.1.1',53))
                                                       ~~~~~~~~~^^^^^^^^^^^^^^^^
OSError: [Errno 101] Network is unreachable
rc=1
OK: C1 connect failed as required (network is isolated)

=== C2. DNS resolution is blocked inside the barrier -> expect non-zero ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --log /tmp/rbC2.log -- python3 -c "import socket; print(socket.gethostbyname('example.com'))"
Traceback (most recent call last):
  File "<string>", line 1, in <module>
    import socket; print(socket.gethostbyname('example.com'))
                         ~~~~~~~~~~~~~~~~~~~~^^^^^^^^^^^^^^^
socket.gaierror: [Errno -3] Temporary failure in name resolution
rc=1
OK: C2 DNS resolution failed as required (network is isolated)

=== C3. positive control: an allowed read still succeeds -> expect 0 ===
$ tools/sealed_readbarrier.sh --allow /etc/hostname --log /tmp/rbC3.log -- cat /etc/hostname
vanir
rc=0
OK: C3 allowed read succeeded, so C1/C2 are not vacuous
selfcheck rc=0
```

The network-isolation claim is now measured, not asserted: C1 fails with `OSError: [Errno 101]
Network is unreachable`, C2 fails with `socket.gaierror: [Errno -3] Temporary failure in name
resolution`, and C3 succeeds in the same barrier, so the failures are not an artefact of a broken
sandbox.

### 3.8 Working-tree state

```
$ git --no-optional-locks status --short
 M tools/barrier_selfcheck.sh
 M tools/sealed_readbarrier.sh
?? research/sealed/barrier-manifest.example.json
?? research/sealed/barrier-manifest.md
?? tools/validate_barrier_manifest.py
```

(Status captured before this receipt was written; the receipt is added on top as
`?? research/receipts/xcii361-barrier-manifest.md`.) Only the in-scope files changed.

## 4. What is still NOT covered

- **No per-open trace.** `strace`/`ptrace` is not installed on this host, so the barrier log still
  records the *reachable set*, not every `open`. The controls show what is mounted and that network
  egress/DNS fail; they do not enumerate the syscalls a command makes.
- **Manifest paths are still supplied by the run author.** They are now schema-validated, canonicalised,
  two-way non-overlap-checked and bound by SHA-256, but the validator does not derive the set from the
  frozen dependency graph and cannot tell whether the allow set is complete or minimal. A schema-valid
  manifest can still be over-broad. Deriving the manifest from the dependency closure remains open.
- **Process-level, not host-level.** A root process outside the namespace can still read anything. The
  barrier is enforcement at the process level.
- **`/etc` drop is opt-in.** `--minimal-system` is not the default; a run that needs `--minimal-system`
  must pass it, and commands needing `/etc/passwd` or `/etc/resolv.conf` may fail under it.
- **No commit, no push.** Changes are left in the working tree on `staging` as required; `main` is
  untouched.
