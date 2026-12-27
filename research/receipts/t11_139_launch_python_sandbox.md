# T11.139.15 — Launch-level Python execution enforcement (bwrap launch sandbox)

- Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
  `1ccf6b2f356fa6aaca20c4f359fc92d52405dca7` (working tree; orchestrator verifies,
  commits and pushes).
- Date: 2026-12-27 (UTC). Measurement directory:
  `research/receipts/t11_139_launch_python_sandbox_measurements/` (all files below
  8 MiB; largest 266 KiB).
- Scope: replace reliance on the PATH shim with a launch-level execution boundary
  for delegated agents; fix the pre-existing runtime-gate test failure without
  weakening the ban; narrow documentation wiring. No engine, bridge, proof,
  admission, coverage, sealed or protected file was modified; no held-out or
  protected probe was made; no upload was performed.
- No Python interpreter was executed outside the sandbox; all interpreter probes
  inside the sandbox are guarded negative controls that failed before interpreter
  startup. The supervisor-only frozen official evaluator (decision 0043) was not
  run. See §9 for disclosures.

## 1. Host facts re-verified (shell only)

Command: recorded in `..._measurements/host_facts.txt`; verbatim:

```text
date_utc=2026-12-27T00:23:00Z
head=1ccf6b2f356fa6aaca20c4f359fc92d52405dca7
branch=staging
bwrap=/usr/bin/bwrap version=bubblewrap 0.13.1
unshare_n_rc=1 out=unshare: unshare failed: Operation not permitted
which -a:
python: /usr/bin/python
python3: /usr/bin/python3
python3.14: /usr/bin/python3.14
readlink -f:
/usr/bin/python3 -> /usr/bin/python3.14
/usr/bin/python3.14 -> /usr/bin/python3.14
/bin/python3 -> /usr/bin/python3.14
/bin/python3.14 -> /usr/bin/python3.14
ls -l:
lrwxrwxrwx 1 root root      10 Dec 17 07:27 /bin/python3 -> python3.14
-rwxr-xr-x 1 root root 6574008 Dec 17 07:27 /bin/python3.14
lrwxrwxrwx 1 root root      10 Dec 17 07:27 /usr/bin/python3 -> python3.14
-rwxr-xr-x 1 root root 6574008 Dec 17 07:27 /usr/bin/python3.14
```

- `bwrap --unshare-net --dev-bind / / /bin/true` returned rc=0 (as in the brief).
- `free -g` before heavy runs: `total 125, used 38, free 72, available 86`;
  disk `/mnt/1tb_kingston` had `8.7G` available during the final captures
  (≥ 3 GB kept free).

## 2. Dynamically discovered interpreter paths (resolved)

The wrapper discovers candidates at launch with `fd --hidden --no-ignore
--type executable --type symlink` over every real top-level filesystem
(`/proc`, `/sys`, `/dev` excluded; top-level symlinks are covered by the real
`/usr` scan and explicit `/bin`, `/usr/local/bin` aliases), plus PATH entries and
canonical aliases. The name filter accepts interpreter basenames (`python`,
`pythonw`, versioned `pythonN(.N)*[dmtu]` and `-dbg`, `pypy*`, `micropython*`,
`graalpy*`, `jython*`, `ironpython*`) and rejects tool/config names such as
`python3-config` or `python_runtime_gate`.

- Discovered candidate paths: **291** (`..._measurements/discovered_paths.txt`).
- Unique resolved targets masked read-only with `/dev/null`: **121**
  (`..._measurements/resolved_targets.txt`, reproduced in Appendix B).
- Representative resolved targets (all masked): `/usr/bin/python3.14`
  (covers `/usr/bin/python`, `/usr/bin/python3`, `/bin/python`, `/bin/python3`,
  `/bin/python3.14` through symlinks), pipx venv interpreters
  (`/home/one/.local/share/pipx/venvs/huggingface-hub/bin/python*`,
  `.../shell-gpt/...`, `.../openai/...`, shared), `~/.cache/vpython-root.1000/...`,
  `~/.cache/mojo-rs/depot_tools/...`, `~/.cache/codex-runtimes/...`,
  `~/.cache/bazel/.../execroot/__main__/python`,
  `~/.local/share/containers/storage/overlay/.../diff/usr/bin/python3.*`,
  `~/Desktop/DEV DOCUMENTATION 2026/.../.venv/bin/python*`,
  `/usr/lib/nsight-systems/.../python/bin/python`,
  `/usr/lib/nsight-compute/.../python/bin/python`,
  `/var/lib/flatpak/runtime/.../files/bin/python*`,
  `/opt/android-sdk/.../python3/bin/python3*`,
  `/mnt/1tb_kingston/{WeftFS/.docker-cache/venv,docker/overlay2/...,cachyos-kernel-manager-rs/vm/...}`,
  `/mnt/256gb_btrfs/.../.venv/bin/python*`,
  `$ROOT/.bench/kf01b/bin/pypy3`, `$ROOT/.bench/anchor-attempt/venv/bin/python*`,
  `$ROOT/.bench/ots-venv/bin/python*`, and the committed PATH shim scripts
  `$ROOT/tools/no-python-shim/{python,python3,python3.14}` (masked
  conservatively; the shim is a script, not an interpreter).
- Symlinks are neutralised by masking their resolved target; bwrap refuses to
  mount on a symlink destination (`Can't mount on symlink destination`), which
  was confirmed experimentally and avoided by masking real targets only.

## 3. Committed wrapper and verified launch command

- Wrapper: `tools/python_free_launch.sh` (new, executable, shell only).
- Selftest: `tools/python_free_launch_selftest.sh` (new, executable, shell only).
- Mandatory delegation launch command:

```bash
tools/python_free_launch.sh -- <command> [args...]
```

  (The optional `--` separator was verified; `--list-blocked` prints the
  discovered candidate/target paths without launching. The wrapper is also
  at the repository path `/mnt/1tb_kingston/Tekmerion/tools/python_free_launch.sh`.)

Mechanism and fail-closed properties:

1. `bwrap` is resolved from `PYTHON_FREE_LAUNCH_BWRAP` (absolute executable only;
   a relative path or missing/unusable binary refuses). Discovery requires `fd`,
   `readlink`, `mktemp`, `id`; absence refuses.
2. Every candidate is resolved with `readlink -f`; the resolved target must be a
   regular file (a non-regular/unresolvable candidate refuses). Each resolved
   target gets `--ro-bind /dev/null <target>` in the new mount namespace. A
   zero-mask discovery refuses (`no interpreter executables discovered: refusing
   to claim a boundary`).
3. bwrap arguments: `--unshare-net --unshare-user --disable-userns
   --assert-userns-disabled --unshare-pid --die-with-parent --dev-bind / /`,
   then masks, host IPC masks, and `--proc /proc` last (the ordering was verified:
   `--proc /proc` before `--dev-bind / /` is overwritten by the host `/proc`).
4. Host control/display IPC is hidden: `/run/user/$UID/bus`,
   `/run/dbus/system_bus_socket`, `/run/docker.sock`,
   `/run/containerd/containerd.sock`, `/run/ssh-unix-local/socket`,
   `/run/libvirt/libvirt-sock{,-ro}`, `/run/polkit/agent-helper.socket`,
   `/run/tailscale/tailscaled.sock`, `/run/avahi-daemon/socket`,
   `/run/mullvad-vpn` are replaced with `/dev/null`; `/run/user/$UID/systemd`,
   `/run/user/$UID/.dbus-proxy`, `/run/user/$UID/.flatpak/wl`, `/run/systemd`,
   `/tmp/.X11-unix`, `/tmp/.ICE-unix`, `/tmp/.XIM-unix` are tmpfs; Wayland
   sockets `/run/user/$UID/wayland-*` are `/dev/null`-bound. Only existing paths
   are masked. Two real bypasses were discovered and closed during this work:
   `systemd-run --user` ran a command in the host mount namespace before the
   user-systemd/bus masks, and `docker ps` reached the root Docker daemon because
   user `one` is in host group `docker`; both now fail (see §4).
5. A preflight runs the exact same bwrap arguments with a shell that checks every
   reported candidate/target path with `test -x`; if any path is still executable
   inside the sandbox the wrapper exits non-zero without launching the command.
   Missing/unusable `bwrap` also refuses (`bwrap_missing`, `bwrap_unusable`,
   `bwrap_relative` verified).
6. Verified sandbox identity inside: `uid=1000 gid=1000`, `CapEff=0`, `CapBnd=0`,
   `NoNewPrivs=1`, `Seccomp=0`, new PID namespace (`pid=2`) and fresh `/proc`.
   `unshare -U/-m/-Ur`, nested `bwrap`, `mount`, `umount`, `chroot`, `nsenter`,
   `sudo -n`, `systemd-run --user`, `systemctl --user`, `busctl` (user/system),
   `docker ps/version`, `virsh`, `socat` to `/run/ssh-unix-local/socket`, and
   `xdotool getdisplay` all returned non-zero inside; `/proc/1/root` does not
   expose an executable interpreter; copying the masked path is refused.
7. Outside the sandbox nothing is changed: `/usr/bin/python3.14` remains its
   original ELF regular executable, the PATH shim selftest still passes, and the
   outside `hf` binary/shebang/interpreter are intact (§4).

## 4. Selftest, probe evidence and toolchain results

### 4.1 New selftest: exact command and verbatim outputs

Command:

```bash
bash tools/python_free_launch_selftest.sh
```

Result: rc=0; `INSIDE SUMMARY pass=330 fail=0`; `OUTSIDE SUMMARY pass=19 fail=0`;
`python_free_launch_selftest: OK pass=19`. Full verbatim output (5961 lines,
266 KiB) is in `..._measurements/python_free_launch_selftest.out`.

Key verbatim excerpts:

```text
=== OUTSIDE SANDBOX ===
host_date=2026-12-27T00:21:55Z
...
OK blocked-list generated lines=291
...
--- fail-closed launch tests ---
OK refused bwrap_missing rc=1 out=python_free_launch: REFUSE: bwrap executable missing or not executable: /nonexistent/bwrap
OK refused bwrap_unusable rc=1 out=python_free_launch: REFUSE: sandbox preflight failed (bwrap unusable or interpreter masking not effective)
OK refused bwrap_relative rc=1 out=python_free_launch: REFUSE: bwrap path must be absolute: bwrap
--- outside tool/publication checks (no hf execution) ---
--- git_version (rc=0) ---
git version 2.98.0
--- git_xet_version (rc=0) ---
git-xet 0.2.1
hf_bin=/home/one/.local/bin/hf hf_target=/home/one/.local/share/pipx/venvs/huggingface-hub/bin/hf hf_shebang=#!/home/one/.local/share/pipx/venvs/huggingface-hub/bin/python -E hf_interp=/home/one/.local/share/pipx/venvs/huggingface-hub/bin/python
OK hf interpreter intact and executable outside sandbox: /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python
OK host /usr/bin/python3.14 remains a regular executable outside
lrwxrwxrwx 1 root root      10 Dec 17 07:27 /usr/bin/python3 -> python3.14
-rwxr-xr-x 1 root root 6574008 Dec 17 07:27 /usr/bin/python3.14
--- PATH shim selftest (restricted PATH avoids executing hf) ---
OK refused python rc=126
OK refused python3 rc=126
OK refused python3.14 rc=126
OK direct shim refused rc=126
OK git-xet unaffected
SKIP hf not installed
no-python-shim selftest: OK
OK no-python-shim selftest passed (hf skipped to honor no-interpreter rule)
--- inside-sandbox selftest ---
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
=== INSIDE SANDBOX ===
uid=1000 gid=1000 pid=2 cwd=/mnt/1tb_kingston/Tekmerion
CapEff:	0000000000000000
CapBnd:	0000000000000000
NoNewPrivs:	1
Seccomp:	0
Seccomp_filters:	0
OK capabilities empty CapEff=0000000000000000 CapBnd=0000000000000000
OK NoNewPrivs=1
--- explicit interpreter path probes ---
OK mask-probe /usr/bin/python rc=126 err=...: /usr/bin/python: Permission denied
OK mask-probe /usr/bin/python3 rc=126 err=...: /usr/bin/python3: Permission denied
OK mask-probe /usr/bin/python3.14 rc=126 err=...: /usr/bin/python3.14: Permission denied
OK mask-probe /bin/python rc=126 err=...: /bin/python: Permission denied
OK mask-probe /bin/python3 rc=126 err=...: /bin/python3: Permission denied
OK mask-probe /bin/python3.14 rc=126 err=...: /bin/python3.14: Permission denied
OK mask-probe /usr/local/bin/python3 rc=127 err=...: /usr/local/bin/python3: No such file or directory
OK mask-probe /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python rc=126 err=...: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/kf01b/bin/pypy3 rc=126 err=...: Permission denied
OK mask-probe /usr/lib/nsight-systems/host-linux-x64/python/bin/python rc=126 err=...: Permission denied
--- PATH lookup probes ---
OK mask-probe PATH python rc=126 resolved=/usr/bin/python err=...: /usr/bin/python: Permission denied
OK mask-probe PATH python3 rc=126 resolved=/usr/bin/python3 err=...: /usr/bin/python3: Permission denied
OK mask-probe PATH python3.14 rc=126 resolved=/usr/bin/python3.14 err=...: /usr/bin/python3.14: Permission denied
--- all discovered candidate/target probes ---
...
DISCOVERED_LIST_LINES=291 PROBES_PASS=282 PROBES_FAIL=0
--- hf publication-path probe inside sandbox ---
OK hf masked-probe rc=126 interp=/home/one/.local/share/pipx/venvs/huggingface-hub/bin/python err=...: /home/one/.local/bin/hf: /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python: bad interpreter: Permission denied
```

All 291 discovered candidate/target paths were probed inside the sandbox and
refused (Appendix A contains every attempt line; the guarded probe never executes
a path that is still executable). Escape probes verbatim:

```text
--- escape / privilege probes ---
OK refused unshare_U rc=1 out=unshare: unshare failed: No space left on device
OK refused unshare_m rc=1 out=unshare: unshare failed: Operation not permitted
OK refused unshare_Ur rc=1 out=unshare: unshare failed: No space left on device
OK refused nested_bwrap rc=1 out=bwrap: Creating new namespace failed: nesting depth or /proc/sys/user/max_*_namespaces exceeded (ENOSPC)
OK refused mount_tmpfs rc=32 out=mount: /tmp: must be superuser to use mount.
OK refused umount_proc rc=32 out=umount: /proc: must be superuser to unmount.
OK refused chroot_root rc=125 out=chroot: cannot change root directory to '/': Operation not permitted
OK refused nsenter_host rc=1 out=nsenter: reassociate to namespace 'ns/mnt' failed: Operation not permitted
OK refused sudo_n rc=1 out=sudo: /etc/sudo.conf is owned by uid 65534, should be 0
OK refused systemd_run rc=1 out=Failed to connect to user scope bus via local transport: Connection refused
OK refused systemctl_user rc=1 out=offline
OK refused busctl_user rc=1 out=Failed to connect to user scope bus via local transport: Connection refused
OK refused busctl_system rc=1 out=Failed to connect to system scope bus via local transport: Connection refused
OK refused docker_ps rc=1 out=Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?
OK refused docker_version rc=1 out=Client:
OK refused virsh_system rc=1 out=Authorization not available. Check if polkit service is running or see debug message for more information.
OK refused socat_ssh rc=1 out=2026/12/27 00:21:59 socat[1923] E connect(, AF=1 "/run/ssh-unix-local/socket", 28): Connection refused
OK refused xdotool_display rc=1 out=Failed creating new xdo instance.
OK /proc/1/root interpreter masked/absent
OK copy-from-masked-interpreter refused rc=1 out=cp: cannot open '/usr/bin/python3.14' for reading: Permission denied
```

Legitimate toolchain and `cap.sh` inside the sandbox (all under `tools/cap.sh`
where noted), verbatim excerpts:

```text
--- rustc_version (rc=0) ---
rustc 1.98.0 (88d9e12ae 2026-08-18)
--- cargo_version (rc=0) ---
cargo 1.98.0 (797e8a9bc 2026-08-05)
--- ocaml_version (rc=0) ---
The OCaml toplevel, version 5.5.2
--- ocamlopt_version (rc=0) ---
5.5.2
--- hol_switch_ocaml_version (rc=0) ---
The OCaml toplevel, version 5.4.0
--- git_version (rc=0) ---
git version 2.98.0
--- git_xet_version (rc=0) ---
git-xet 0.2.1
--- cap_inside_sh (rc=0) ---
cap.sh: preflight memory available_gb=86 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
cap_inside_ok
masked_ok
cap.sh: group=2014 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
--- rustc_compile_capped (rc=0) ---
cap.sh: preflight memory available_gb=86 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
rustc_inside_ok
cap.sh: group=2051 rc=0 sampled_group_peak_rss_kb=119300 max_process_vmhwm_kb=119120 elapsed_s=0.046
--- cargo_build_capped (rc=0) ---
cap.sh: preflight memory available_gb=86 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
cargo_inside_ok
cap.sh: group=2149 rc=0 sampled_group_peak_rss_kb=29628 max_process_vmhwm_kb=23652 elapsed_s=0.058
--- ocaml_compile_capped (rc=0) ---
cap.sh: preflight memory available_gb=86 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
ocaml_inside_ok
cap.sh: group=2257 rc=0 sampled_group_peak_rss_kb=18824 max_process_vmhwm_kb=14976 elapsed_s=0.036
--- hol_startup_capped (rc=0) ---
... (full HOL Light startup output in the measurement file)
    * HOL-Light syntax in effect *

	Camlp5 parsing version (HOL-Light) 8.04.00

# HOL_INSIDE_SANDBOX_OK
File "help.ml" already loaded
val it : unit = ()
# cap.sh: group=2314 rc=0 sampled_group_peak_rss_kb=130440 max_process_vmhwm_kb=112792 elapsed_s=37.365
INSIDE SUMMARY pass=330 fail=0
```

`cap.sh` outside wrapping the wrapper also works:

```bash
tools/cap.sh --timeout 120 2G -- tools/python_free_launch.sh -- /bin/sh -c 'echo wrapped_under_cap_ok; test ! -x /usr/bin/python3.14 && echo masked_ok'
```

```text
cap.sh: preflight memory available_gb=86 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
wrapped_under_cap_ok
masked_ok
cap.sh: group=3239204 rc=0 sampled_group_peak_rss_kb=280528 max_process_vmhwm_kb=287652 elapsed_s=1.097
```

Saved in `..._measurements/cap_outside_wrapper.out`.

### 4.2 Existing PATH shim selftest

Because the existing shim selftest invokes `hf --help` when `hf` is on PATH and
that would start a Pipx interpreter outside the sandbox, it was run with a
restricted PATH that provides `git-xet` but not `hf` (read-only `hf` inspection
above substitutes for executing it):

```bash
PATH="$ROOT/tools/no-python-shim:/tmp/gitxet-bin:/usr/bin:/bin" bash tools/no-python-shim/selftest.sh
```

```text
OK refused python rc=126
OK refused python3 rc=126
OK refused python3.14 rc=126
OK direct shim refused rc=126
OK git-xet unaffected
SKIP hf not installed
no-python-shim selftest: OK
```

Saved in `..._measurements/no_python_shim_selftest.out`. Inside the sandbox,
`hf --help` itself fails before interpreter startup (`bad interpreter: Permission
denied`), so publication cannot run in a delegated sandbox; it remains available
only in the supervising process.

## 5. Runtime-gate test fix without weakening the ban

- Failing test: `tests/t11_131_8a_python_runtime_gate.rs::
  test_python_runtime_gate_real_repository_is_clean`. At base HEAD it failed in
  the `python_runtime_gate` step on `README.md:733`: the live prose contained the
  literal runnable-looking token `python3 --version`. The test also calls
  `port_inventory --check`, which was stale at base HEAD because committed caller
  lists had drifted (`added=[] removed=[] modified=[]` in the file map; the diff
  was caller-list counts/paths only).
- Principled fix: (a) rewrote the README prose to say "one accidental interpreter
  version probe (see the cited receipt)" — no live README line presents a
  runnable interpreter command; the prohibition and the test's real-repository
  scan were not touched or relaxed; (b) regenerated the deterministic derived
  ledgers with their native Rust tools: `port_inventory --root . --write`,
  `port_acceptance --root . --write`, `port_parity --root . --write`. The changes
  are generated hashes/caller counts/scanned-file counts only (inventory:
  6 lines; acceptance: 4 lines; parity: 2 lines). No hand edit of any ledger or
  gate was made; the gate's `LEGACY_EXCEPTIONS` stay empty and the test assertions
  are unchanged.
- No other runtime-gate test around this area fails: the `t11_131_8a` suite
  passed; `t11_132_5_python_independence`, `t11_132_1_oracle_parity`
  (`frozen_support_modules_are_retained_verified_and_not_deleted`),
  `t11_132_4_port_acceptance` (full), `t11_131_0_1_inventory_foundation` and
  `t11_131_9_port_parity` (full) all passed.

Commands and verbatim summary lines (full logs in `..._measurements/`):

```bash
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_131_8a_python_runtime_gate
```

```text
running 12 tests
...
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
cap.sh: group=3243320 rc=0 sampled_group_peak_rss_kb=28172 max_process_vmhwm_kb=31340 elapsed_s=0.257
```

```bash
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_132_5_python_independence
# result: 2 passed; 0 failed (cap rc=0; group=3243494)
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_132_1_oracle_parity frozen_support_modules_are_retained_verified_and_not_deleted -- --exact
# result: 1 passed; 0 failed (cap rc=0; group=3243634)
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_132_4_port_acceptance
# result: 2 passed; 0 failed (cap rc=0; group=3243701)
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_131_0_1_inventory_foundation
# result: 1 passed; 0 failed (cap rc=0; group=3243981)
tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_131_9_port_parity
# result: 2 passed; 0 failed (cap rc=0; group=3244052)
```

- Rebuild note (pre-existing, disclosed): a default debug-profile `cargo test`
  under `tools/cap.sh` failed compiling the `tekmerion` library with
  `memory allocation ... failed` at 8G (peak 7.4 GB RSS) and
  `rustc-LLVM ERROR: out of memory` at 16G (peak 13.5 GB RSS); this is the known
  compile-OOM tracked by `T11.139.16`, not caused by this change. The
  `tools/cap_cargo.sh` path sets `CARGO_PROFILE_{DEV,TEST}_DEBUG=0`, completed
  compilation under 16G, and ran the full suites above (the runtime-gate suite
  was also verified against the pre-existing compiled test binary
  `target/debug/deps/t11_131_8a_python_runtime_gate-733c33c0cc897947`, which
  passed the fixed test directly before the rebuild).

## 6. Documentation wiring

- `tools/no-python-shim/README.md`: states the launch wrapper is mandatory and
  the PATH shim is secondary; documents the exact launch command, fail-closed
  properties, socket masks, receipt and selftests.
- `AGENTS.md` §11: adds the mandatory delegated launch wrapper, fail-closed
  preflight, secondary role of the PATH shim, outside-sandbox publication and the
  "log negative-control attempts and continue" rule.
- `README.md`: replaced the live prose runnable-looking command with a receipt
  reference and notes the launch wrapper alongside the PATH shim.
- `CHANGELOG.md`: Unreleased entry for T11.139.15.
- `TODO.md`: T11.139.15 progress line added (item left open for orchestrator
  verification/commit; `TODO.md` size 98,671 bytes < 100,000).

## 7. Changed files (working tree; orchestrator commits)

New:
- `tools/python_free_launch.sh` (executable)
- `tools/python_free_launch_selftest.sh` (executable)
- `research/receipts/t11_139_launch_python_sandbox.md`
- `research/receipts/t11_139_launch_python_sandbox_measurements/*`

Modified:
- `README.md` (live-prose fix + wrapper mention)
- `tools/no-python-shim/README.md`
- `AGENTS.md` (§11 wording)
- `CHANGELOG.md`
- `TODO.md`
- `research/todo-index.md`, `research/todo-index.json` (regenerated by native
  `todo_index`)
- `research/rust-port-inventory.json`, `research/rust-port-inventory.md`
  (native `port_inventory --write`)
- `research/rust-port-acceptance-matrix.json` (native `port_acceptance --write`)
- `research/receipts/t11_131_9-parity-matrix.json` (native `port_parity --write`)

Untouched pre-existing untracked files: `Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`.

## 8. Honest limits of the sandbox

Verified guarantees are only those in §3–§4: a bubblewrap mount namespace masks
every interpreter path discovered at launch by the stated name filter and real
top-level/PATH/alias scan; the preflight verifies all reported paths are
non-executable; no capabilities, `NoNewPrivs=1`, user namespaces disabled and
asserted disabled, fresh PID namespace/proc, isolated network namespace, and the
listed host control/display sockets masked; unmount/remount/nested-userns and
the tested escape commands fail. It does **not** guarantee:

- Blocking a statically linked, bundled, renamed, or archive-extracted
  interpreter that is not discovered by name at launch (for example unpacking an
  interpreter from a package cache/archive or embedding a Python runtime under a
  non-interpreter filename); a deferred/renamed copy created after launch is not
  masked by the launch snapshot.
- Scanning inside directories unreadable to the launching user (for example
  `.bench/ml_files`, mode 000), which are not traversed by discovery; a same-uid
  agent could change permissions on its own files.
- An adversarial kernel/LSM/VM-level isolation guarantee: this is a mount/IPC
  boundary plus capability/userns restrictions, not a VM. Other same-user host
  services, display transports, persistence files in writable home/repo paths,
  or future sockets not in the masked list are not comprehensively isolated.
- Preventing an agent from writing files it can access (the repository and home
  remain writable for legitimate work); the boundary is about interpreter
  execution in the delegated process, not filesystem integrity or supply-chain
  isolation.
- Freezing or verifying the host's own privileged operations; the supervising
  orchestrator's publication (`hf`) and official evaluator remain outside.

## 9. Disclosures and resource record

- Interpreter probes: only negative-control attempts inside the sandbox, each
  guarded by a non-executable check; no interpreter started. No Python script was
  written, edited, built, measured or verified.
- `tools/no-python-shim/selftest.sh` was run with a restricted PATH to skip its
  `hf --help` invocation (which would otherwise start a Pipx interpreter outside
  the sandbox); the outside `hf` check is read-only and no upload occurred.
- Two host bypasses were found and closed during implementation: `systemd-run
  --user` (user systemd/bus IPC) and Docker (user `one` is in host group
  `docker`); both are now masked inside the sandbox and fail in probes.
- Resource notes: `free -g` recorded before heavy runs (available 82–87 GiB);
  disk kept at 8.7–8.8 GiB free (≥ 3 GiB); every heavy/compile run used
  `tools/cap.sh` or `tools/cap_cargo.sh`, one at a time; cap summaries are in
  §4 and measurement files. The failed 8G/16G debug compile attempts are recorded
  in §5.
- Derived-ledger regeneration (inventory, acceptance, parity) was needed to keep
  the existing gate and dependent tests clean after the base-HEAD stale caller
  list; performed with native Rust tools only, no hand edits.
- Orchestrator retains git commit/push and publication; this work did not commit
  or push.

## Appendix A — all selftest probe/refusal lines (verbatim)

OK refused bwrap_missing rc=1 out=python_free_launch: REFUSE: bwrap executable missing or not executable: /nonexistent/bwrap
OK refused bwrap_unusable rc=1 out=python_free_launch: REFUSE: sandbox preflight failed (bwrap unusable or interpreter masking not effective)
OK refused bwrap_relative rc=1 out=python_free_launch: REFUSE: bwrap path must be absolute: bwrap
OK refused python rc=126
OK refused python3 rc=126
OK refused python3.14 rc=126
OK mask-probe /usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/bin/python: Permission denied
OK mask-probe /usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/bin/python3: Permission denied
OK mask-probe /usr/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/bin/python3.14: Permission denied
OK mask-probe /bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /bin/python: Permission denied
OK mask-probe /bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /bin/python3: Permission denied
OK mask-probe /bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /bin/python3.14: Permission denied
OK mask-probe /usr/local/bin/python3 rc=127 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/local/bin/python3: No such file or directory
OK mask-probe /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/kf01b/bin/pypy3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/kf01b/bin/pypy3: Permission denied
OK mask-probe /usr/lib/nsight-systems/host-linux-x64/python/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/lib/nsight-systems/host-linux-x64/python/bin/python: Permission denied
OK mask-probe PATH python rc=126 resolved=/usr/bin/python err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 93: /usr/bin/python: Permission denied
OK mask-probe PATH python3 rc=126 resolved=/usr/bin/python3 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 93: /usr/bin/python3: Permission denied
OK mask-probe PATH python3.14 rc=126 resolved=/usr/bin/python3.14 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 93: /usr/bin/python3.14: Permission denied
OK mask-probe /opt/android-sdk/ndk/26.1.10909125/toolchains/llvm/prebuilt/linux-x86_64/python3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /opt/android-sdk/ndk/26.1.10909125/toolchains/llvm/prebuilt/linux-x86_64/python3/bin/python3: Permission denied
OK mask-probe /opt/android-sdk/ndk/26.1.10909125/toolchains/llvm/prebuilt/linux-x86_64/python3/bin/python3.10 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /opt/android-sdk/ndk/26.1.10909125/toolchains/llvm/prebuilt/linux-x86_64/python3/bin/python3.10: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python3.13: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python3.14: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/lib/modules/7.1.8-1-cachyos/build/scripts/dummy-tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/lib/modules/7.1.8-1-cachyos/build/scripts/dummy-tools/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/WeftFS/.docker-cache/venv/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/WeftFS/.docker-cache/venv/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/WeftFS/.docker-cache/venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/WeftFS/.docker-cache/venv/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/WeftFS/.docker-cache/venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/WeftFS/.docker-cache/venv/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python3.13: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python3.14: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python: Permission denied
OK mask-probe /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3: Permission denied
OK mask-probe /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3.11: Permission denied
OK mask-probe /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python3.13: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python: Permission denied
OK mask-probe /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3: Permission denied
OK mask-probe /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3.11: Permission denied
OK mask-probe /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python3.14: Permission denied
OK mask-probe /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python2-bin/python2 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python2-bin/python2: Permission denied
OK mask-probe /usr/lib/modules/7.4.0-5-cachyos/build/scripts/dummy-tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/lib/modules/7.4.0-5-cachyos/build/scripts/dummy-tools/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python-bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python-bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python2-bin/python2 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python2-bin/python2: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python-bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python-bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/share/binfmts/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/share/binfmts/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-rootfs/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-rootfs/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-rootfs/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-rootfs/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python3: Permission denied
OK mask-probe /usr/lib/nsight-compute/host/target-linux-x64/python/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/lib/nsight-compute/host/target-linux-x64/python/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python3.13: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/ed1a544d18ebd7ad07ada71caf23e74c827fc6fe7b2a31ef31a091f482de9c96/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/ed1a544d18ebd7ad07ada71caf23e74c827fc6fe7b2a31ef31a091f482de9c96/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/ed1a544d18ebd7ad07ada71caf23e74c827fc6fe7b2a31ef31a091f482de9c96/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/ed1a544d18ebd7ad07ada71caf23e74c827fc6fe7b2a31ef31a091f482de9c96/diff/usr/bin/python3: Permission denied
OK mask-probe /usr/lib/nsight-systems/target-linux-x64/python/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /usr/lib/nsight-systems/target-linux-x64/python/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/d93f71b5089562f0e22d79a76916c52c924f5f9a1858ab27927ec6fed9158076/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/d93f71b5089562f0e22d79a76916c52c924f5f9a1858ab27927ec6fed9158076/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/d93f71b5089562f0e22d79a76916c52c924f5f9a1858ab27927ec6fed9158076/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/d93f71b5089562f0e22d79a76916c52c924f5f9a1858ab27927ec6fed9158076/diff/usr/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python3.14: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/Desktop/DEV DOCUMENTATION 2026/developer-support-troubleshooting-lab/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/Desktop/DEV DOCUMENTATION 2026/developer-support-troubleshooting-lab/.venv/bin/python3.14: Permission denied
OK mask-probe /home/one/Desktop/DEV DOCUMENTATION 2026/developer-support-troubleshooting-lab/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/Desktop/DEV DOCUMENTATION 2026/developer-support-troubleshooting-lab/.venv/bin/python3: Permission denied
OK mask-probe /home/one/Desktop/DEV DOCUMENTATION 2026/developer-support-troubleshooting-lab/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/Desktop/DEV DOCUMENTATION 2026/developer-support-troubleshooting-lab/.venv/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python3.13: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ecadfd8cce78840d6abab8de889640e7c29f7e380e25c71ab0750ec171614a4f/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ecadfd8cce78840d6abab8de889640e7c29f7e380e25c71ab0750ec171614a4f/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ecadfd8cce78840d6abab8de889640e7c29f7e380e25c71ab0750ec171614a4f/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ecadfd8cce78840d6abab8de889640e7c29f7e380e25c71ab0750ec171614a4f/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python2-bin/python2 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python2-bin/python2: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python-bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python-bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-18a42173dc0c9a02c8230212c978b14cc3bbcff173f95dfa954cdaaa04f4a172-rootfs/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-18a42173dc0c9a02c8230212c978b14cc3bbcff173f95dfa954cdaaa04f4a172-rootfs/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-18a42173dc0c9a02c8230212c978b14cc3bbcff173f95dfa954cdaaa04f4a172-rootfs/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-18a42173dc0c9a02c8230212c978b14cc3bbcff173f95dfa954cdaaa04f4a172-rootfs/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python2-bin/python2 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python2-bin/python2: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python-bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python-bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/share/binfmts/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/share/binfmts/python3.11: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python3.13: Permission denied
OK mask-probe /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/e53760e7dd343d2b0b4a4b13bc74c6cd80c59338d929950367f3e1325b00a2f7/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/e53760e7dd343d2b0b4a4b13bc74c6cd80c59338d929950367f3e1325b00a2f7/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/e53760e7dd343d2b0b4a4b13bc74c6cd80c59338d929950367f3e1325b00a2f7/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/e53760e7dd343d2b0b4a4b13bc74c6cd80c59338d929950367f3e1325b00a2f7/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/alias-test/daemon-data/overlay2/d795d0a9fb0e757ed506a0852f2ac3de055b9ce3858d40089ef2293c847dc24d/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/alias-test/daemon-data/overlay2/d795d0a9fb0e757ed506a0852f2ac3de055b9ce3858d40089ef2293c847dc24d/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/alias-test/daemon-data/overlay2/d795d0a9fb0e757ed506a0852f2ac3de055b9ce3858d40089ef2293c847dc24d/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/alias-test/daemon-data/overlay2/d795d0a9fb0e757ed506a0852f2ac3de055b9ce3858d40089ef2293c847dc24d/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/share/binfmts/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/share/binfmts/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/binfmts/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/binfmts/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/lintian/overrides/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/lintian/overrides/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/lintian/overrides/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/lintian/overrides/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/pipx/shared/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/shared/bin/python3.14: Permission denied
OK mask-probe /home/one/.local/share/pipx/shared/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/shared/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/pipx/shared/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/shared/bin/python: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python3.14: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/openai/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/openai/bin/python3.14: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/openai/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/openai/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/openai/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/openai/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3.11: Permission denied
OK mask-probe /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/shell-gpt/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/shell-gpt/bin/python3.14: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/shell-gpt/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/shell-gpt/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/pipx/venvs/shell-gpt/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/pipx/venvs/shell-gpt/bin/python: Permission denied
OK mask-probe /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3: Permission denied
OK mask-probe /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python3.11: Permission denied
OK mask-probe /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/source/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/source/bin/python3.14: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/source/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/source/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/source/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/source/bin/python: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/048a838c735f30a7b50e63660017650772da3db874b81496e1be0a405d45add7/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/048a838c735f30a7b50e63660017650772da3db874b81496e1be0a405d45add7/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/048a838c735f30a7b50e63660017650772da3db874b81496e1be0a405d45add7/diff/usr/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/048a838c735f30a7b50e63660017650772da3db874b81496e1be0a405d45add7/diff/usr/bin/python3.13: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/cpython+cg0qc7pasmeotttu249p8shcko/contents/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/cpython+cg0qc7pasmeotttu249p8shcko/contents/bin/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/cpython+cg0qc7pasmeotttu249p8shcko/contents/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/cpython+cg0qc7pasmeotttu249p8shcko/contents/bin/python3.11: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3.14: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python3.11: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python3.11: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python3.11: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python3.11: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python3.11: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/be95fc452a14769fe0e60816513c49292c63333048f098ddc98d7956ffbb1691/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/be95fc452a14769fe0e60816513c49292c63333048f098ddc98d7956ffbb1691/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/be95fc452a14769fe0e60816513c49292c63333048f098ddc98d7956ffbb1691/diff/usr/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/be95fc452a14769fe0e60816513c49292c63333048f098ddc98d7956ffbb1691/diff/usr/bin/python3.13: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/29cd9d76a839eea9d04de44b3f4b3d75070bbd072f87fec77d912dbd93d298c4/diff/usr/local/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/29cd9d76a839eea9d04de44b3f4b3d75070bbd072f87fec77d912dbd93d298c4/diff/usr/local/bin/python3.12: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/29cd9d76a839eea9d04de44b3f4b3d75070bbd072f87fec77d912dbd93d298c4/diff/usr/local/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/29cd9d76a839eea9d04de44b3f4b3d75070bbd072f87fec77d912dbd93d298c4/diff/usr/local/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/10f210f2f5bf0e6d2bec9f3cd2f697bf672595269e5e8bc4f00dc3067924e842/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/10f210f2f5bf0e6d2bec9f3cd2f697bf672595269e5e8bc4f00dc3067924e842/diff/usr/bin/python3.12: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/10f210f2f5bf0e6d2bec9f3cd2f697bf672595269e5e8bc4f00dc3067924e842/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/10f210f2f5bf0e6d2bec9f3cd2f697bf672595269e5e8bc4f00dc3067924e842/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.8/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.8/bin/python3: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.8/bin/python3.8 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.8/bin/python3.8: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.11/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.11/bin/python3: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.11/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.11/bin/python3.11: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/bb0622e7a071661d3aed89f941930b333bfcc13d43e4161a70bdf4940fc35123/diff/usr/local/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/bb0622e7a071661d3aed89f941930b333bfcc13d43e4161a70bdf4940fc35123/diff/usr/local/bin/python3.12: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/bb0622e7a071661d3aed89f941930b333bfcc13d43e4161a70bdf4940fc35123/diff/usr/local/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/bb0622e7a071661d3aed89f941930b333bfcc13d43e4161a70bdf4940fc35123/diff/usr/local/bin/python3: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/python2-bin/python2 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/python2-bin/python2: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python3: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python3.11 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python3.11: Permission denied
OK mask-probe /home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/9f7769757f69848481a7406249c8330f74028c7efa2c60592da8ae977cb4c6fd/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/9f7769757f69848481a7406249c8330f74028c7efa2c60592da8ae977cb4c6fd/diff/usr/bin/python3.12: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/9f7769757f69848481a7406249c8330f74028c7efa2c60592da8ae977cb4c6fd/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/9f7769757f69848481a7406249c8330f74028c7efa2c60592da8ae977cb4c6fd/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.cache/mojo-rs/depot_tools/python-bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/mojo-rs/depot_tools/python-bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/1f43b041d59911f5702bec00937cca092c03c43b99bb30e8f3acf2d1a8165792/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/1f43b041d59911f5702bec00937cca092c03c43b99bb30e8f3acf2d1a8165792/diff/usr/bin/python3.12: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/1f43b041d59911f5702bec00937cca092c03c43b99bb30e8f3acf2d1a8165792/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/1f43b041d59911f5702bec00937cca092c03c43b99bb30e8f3acf2d1a8165792/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3.12: Permission denied
OK mask-probe /home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3: Permission denied
OK mask-probe /home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/gnucobol-testsuite/daemon-data/overlay2/1f2d0b6b631ada6dbbd3c2b5d063e6e012b8c342c36447bb8ff1138d60a9e915/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/gnucobol-testsuite/daemon-data/overlay2/1f2d0b6b631ada6dbbd3c2b5d063e6e012b8c342c36447bb8ff1138d60a9e915/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/gnucobol-testsuite/daemon-data/overlay2/1f2d0b6b631ada6dbbd3c2b5d063e6e012b8c342c36447bb8ff1138d60a9e915/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/gnucobol-testsuite/daemon-data/overlay2/1f2d0b6b631ada6dbbd3c2b5d063e6e012b8c342c36447bb8ff1138d60a9e915/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/bbb8456b383dc11411ccaa848c1d9f854005c5069dc5e01c1b7c22e28b95b301/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/bbb8456b383dc11411ccaa848c1d9f854005c5069dc5e01c1b7c22e28b95b301/diff/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/containers/storage/overlay/bbb8456b383dc11411ccaa848c1d9f854005c5069dc5e01c1b7c22e28b95b301/diff/usr/bin/python3.9 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/containers/storage/overlay/bbb8456b383dc11411ccaa848c1d9f854005c5069dc5e01c1b7c22e28b95b301/diff/usr/bin/python3.9: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3.7m rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3.7m: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3.7 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3.7: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3m rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3m: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/sniper_platform_3.0.20261110.268881/files/bin/python3.9 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/sniper_platform_3.0.20261110.268881/files/bin/python3.9: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python3: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python3.9 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python3.9: Permission denied
OK mask-probe /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/source/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/source/bin/python3.14: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/source/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/source/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/source/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/source/bin/python: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/backend/.venv/bin/python: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/mossboundpath/mossboundpath/.venv/bin/python: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/developer-support-troubleshooting-lab/.venv/bin/python: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3.14: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python3: Permission denied
OK mask-probe /mnt/256gb_btrfs/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/256gb_btrfs/infinityabundance/dsfb-oil-gas/crates/dsfb-oil-gas/.venv/bin/python: Permission denied
OK mask-probe /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python3.13: Permission denied
OK mask-probe /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python: Permission denied
OK mask-probe /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/steamrt4_platform_4.0.20261110.268882/files/bin/python3.13 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/steamrt4_platform_4.0.20261110.268882/files/bin/python3.13: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/performance/daemon-data/overlay2/9b9a1fd6834ee6f799763b261d546ce60e9649a11984ccf084e8552f2247894c/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/performance/daemon-data/overlay2/9b9a1fd6834ee6f799763b261d546ce60e9649a11984ccf084e8552f2247894c/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/performance/daemon-data/overlay2/9b9a1fd6834ee6f799763b261d546ce60e9649a11984ccf084e8552f2247894c/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/performance/daemon-data/overlay2/9b9a1fd6834ee6f799763b261d546ce60e9649a11984ccf084e8552f2247894c/diff/usr/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/python3.14: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3.14: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python3: Permission denied
OK mask-probe /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/2tb_crucial/256GB SSD BACKUP/infinityabundance/dsfb/crates/dsfb-database/target/scan-excluded/data_venv/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python3.14: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/anchor-attempt/venv/bin/python3.14 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/anchor-attempt/venv/bin/python3.14: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/anchor-attempt/venv/bin/python rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/anchor-attempt/venv/bin/python: Permission denied
OK mask-probe /mnt/1tb_kingston/Tekmerion/.bench/anchor-attempt/venv/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/Tekmerion/.bench/anchor-attempt/venv/bin/python3: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/valid-corpus/daemon-data/overlay2/a213a04a36ed9fa4dd76d9fe5599c62daee6f9d77427224381865abac250d387/diff/usr/bin/python3.12 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/valid-corpus/daemon-data/overlay2/a213a04a36ed9fa4dd76d9fe5599c62daee6f9d77427224381865abac250d387/diff/usr/bin/python3.12: Permission denied
OK mask-probe /mnt/1tb_kingston/docker/gnucobol-rs/valid-corpus/daemon-data/overlay2/a213a04a36ed9fa4dd76d9fe5599c62daee6f9d77427224381865abac250d387/diff/usr/bin/python3 rc=126 err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: line 73: /mnt/1tb_kingston/docker/gnucobol-rs/valid-corpus/daemon-data/overlay2/a213a04a36ed9fa4dd76d9fe5599c62daee6f9d77427224381865abac250d387/diff/usr/bin/python3: Permission denied
OK hf masked-probe rc=126 interp=/home/one/.local/share/pipx/venvs/huggingface-hub/bin/python err=/mnt/1tb_kingston/Tekmerion/tools/python_free_launch_selftest.sh: /home/one/.local/bin/hf: /home/one/.local/share/pipx/venvs/huggingface-hub/bin/python: bad interpreter: Permission denied
OK refused unshare_U rc=1 out=unshare: unshare failed: No space left on device
OK refused unshare_m rc=1 out=unshare: unshare failed: Operation not permitted
OK refused unshare_Ur rc=1 out=unshare: unshare failed: No space left on device
OK refused nested_bwrap rc=1 out=bwrap: Creating new namespace failed: nesting depth or /proc/sys/user/max_*_namespaces exceeded (ENOSPC)
OK refused mount_tmpfs rc=32 out=mount: /tmp: must be superuser to use mount. 
OK refused umount_proc rc=32 out=umount: /proc: must be superuser to unmount.
OK refused chroot_root rc=125 out=chroot: cannot change root directory to '/': Operation not permitted
OK refused nsenter_host rc=1 out=nsenter: reassociate to namespace 'ns/mnt' failed: Operation not permitted
OK refused sudo_n rc=1 out=sudo: /etc/sudo.conf is owned by uid 65534, should be 0 
OK refused systemd_run rc=1 out=Failed to connect to user scope bus via local transport: Connection refused
OK refused systemctl_user rc=1 out=offline
OK refused busctl_user rc=1 out=Failed to connect to user scope bus via local transport: Connection refused
OK refused busctl_system rc=1 out=Failed to connect to system scope bus via local transport: Connection refused
OK refused docker_ps rc=1 out=Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?
OK refused docker_version rc=1 out=Client: 
OK refused virsh_system rc=1 out=Authorization not available. Check if polkit service is running or see debug message for more information. 
OK refused socat_ssh rc=1 out=2026/12/27 00:21:59 socat[1923] E connect(, AF=1 "/run/ssh-unix-local/socket", 28): Connection refused
OK refused xdotool_display rc=1 out=Failed creating new xdo instance.
OK /proc/1/root interpreter masked/absent
OK copy-from-masked-interpreter refused rc=1 out=cp: cannot open '/usr/bin/python3.14' for reading: Permission denied

## Appendix B — all 121 resolved interpreter targets (verbatim from `readlink -f`)

```text
/home/one/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3.12
/home/one/.cache/mojo-rs/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11
/home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.11/bin/python3.11
/home/one/.cache/mojo-rs/depot_tools/.cipd_bin/3.8/bin/python3.8
/home/one/.cache/mojo-rs/depot_tools/python2-bin/python2
/home/one/.cache/mojo-rs/depot_tools/python3
/home/one/.cache/mojo-rs/depot_tools/python-bin/python3
/home/one/.cache/vpython-root.1000/store/cpython+cg0qc7pasmeotttu249p8shcko/contents/bin/python3
/home/one/.cache/vpython-root.1000/store/cpython+cg0qc7pasmeotttu249p8shcko/contents/bin/python3.11
/home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python
/home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python3
/home/one/.cache/vpython-root.1000/store/python_venv-4k9oteu30ftvfmjb87fekifqcs/contents/bin/python3.11
/home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python
/home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python3
/home/one/.cache/vpython-root.1000/store/python_venv-65dkevaf300kiv7uladitbqn1g/contents/bin/python3.11
/home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python
/home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python3
/home/one/.cache/vpython-root.1000/store/python_venv-7pmlaqgroedcn490vlhbkkbob8/contents/bin/python3.11
/home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python
/home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python3
/home/one/.cache/vpython-root.1000/store/python_venv-82v30hogkf8o262lorh6ln0hlo/contents/bin/python3.11
/home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python
/home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python3
/home/one/.cache/vpython-root.1000/store/python_venv-aqtl5cef78vim0ullkavvf6lc0/contents/bin/python3.11
/home/one/.local/share/containers/storage/overlay/048a838c735f30a7b50e63660017650772da3db874b81496e1be0a405d45add7/diff/usr/bin/python3.13
/home/one/.local/share/containers/storage/overlay/10f210f2f5bf0e6d2bec9f3cd2f697bf672595269e5e8bc4f00dc3067924e842/diff/usr/bin/python3.12
/home/one/.local/share/containers/storage/overlay/1f43b041d59911f5702bec00937cca092c03c43b99bb30e8f3acf2d1a8165792/diff/usr/bin/python3.12
/home/one/.local/share/containers/storage/overlay/29cd9d76a839eea9d04de44b3f4b3d75070bbd072f87fec77d912dbd93d298c4/diff/usr/local/bin/python3.12
/home/one/.local/share/containers/storage/overlay/9f7769757f69848481a7406249c8330f74028c7efa2c60592da8ae977cb4c6fd/diff/usr/bin/python3.12
/home/one/.local/share/containers/storage/overlay/bb0622e7a071661d3aed89f941930b333bfcc13d43e4161a70bdf4940fc35123/diff/usr/local/bin/python3.12
/home/one/.local/share/containers/storage/overlay/bbb8456b383dc11411ccaa848c1d9f854005c5069dc5e01c1b7c22e28b95b301/diff/usr/bin/python3.9
/home/one/.local/share/containers/storage/overlay/be95fc452a14769fe0e60816513c49292c63333048f098ddc98d7956ffbb1691/diff/usr/bin/python3.13
/home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/sniper_platform_3.0.20261110.268881/files/bin/python3.9
/home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/var/tmp-MLL4Z3/usr/bin/python3.9
/home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3.7
/home/one/.local/share/Steam/steamapps/common/SteamLinuxRuntime_soldier/var/tmp-XIKD03/usr/bin/python3.7m
/home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python
/home/one/.var/app/ai.lmstudio.lm-studio/.lmstudio/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3.11
/mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/bin/python3.14
/mnt/1tb_kingston/cachyos-kernel-manager-rs/vm/images/base-rootfs/usr/lib/modules/7.1.8-1-cachyos/build/scripts/dummy-tools/python3
/mnt/1tb_kingston/docker/gnucobol-rs/alias-test/daemon-data/overlay2/d795d0a9fb0e757ed506a0852f2ac3de055b9ce3858d40089ef2293c847dc24d/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/e53760e7dd343d2b0b4a4b13bc74c6cd80c59338d929950367f3e1325b00a2f7/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/daemon-data/overlay2/ed1a544d18ebd7ad07ada71caf23e74c827fc6fe7b2a31ef31a091f482de9c96/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/gnucobol-testsuite/daemon-data/overlay2/1f2d0b6b631ada6dbbd3c2b5d063e6e012b8c342c36447bb8ff1138d60a9e915/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/performance/daemon-data/overlay2/9b9a1fd6834ee6f799763b261d546ce60e9649a11984ccf084e8552f2247894c/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-18a42173dc0c9a02c8230212c978b14cc3bbcff173f95dfa954cdaaa04f4a172-rootfs/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/tmp/noble-rootfs/usr/bin/python3.12
/mnt/1tb_kingston/docker/gnucobol-rs/valid-corpus/daemon-data/overlay2/a213a04a36ed9fa4dd76d9fe5599c62daee6f9d77427224381865abac250d387/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python2-bin/python2
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/88qht2g3v9uyec3arrkdmhfcu/diff/opt/depot_tools/python-bin/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python2-bin/python2
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ebot9r3rrkniv2ul0rf96hwcg/diff/opt/depot_tools/python-bin/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/ecadfd8cce78840d6abab8de889640e7c29f7e380e25c71ab0750ec171614a4f/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python2-bin/python2
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/uzvpzc5x3j59g6w5e0u61rqr5/diff/opt/depot_tools/python-bin/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/bootstrap-2@3.11.8.chromium.35_bin/python3/bin/python3.11
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.11/bin/python3.11
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/.cipd_bin/3.8/bin/python3.8
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python2-bin/python2
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python3
/mnt/1tb_kingston/docker/mojo-rs/data-root/overlay2/wdfbcezb0y9390ghrv0h2n0kc/diff/opt/depot_tools/python-bin/python3
/mnt/1tb_kingston/docker/overlay2/4lmiipnekzdtn34ed286m79mt/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/6ctzk529l78tps0458fnw1dtv/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/8d5wuux584csv89bw5c3lsudu/diff/usr/share/binfmts/python3.11
/mnt/1tb_kingston/docker/overlay2/8h1nz6ffpn043y500agovogjg/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/d93f71b5089562f0e22d79a76916c52c924f5f9a1858ab27927ec6fed9158076/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/overlay2/fftxpnl7yaje5mkshlksah4g7/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/ihgjhcbam4eecsyds3vrlimr6/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/ijzjel9rfe0cw5531tl9of07u/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/j8z6j24ngipofoqw4ds4y28qw/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/l6leq9ppv83oy2uzcimrnbbeh/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/l9gp51iab1lx9ma9ishorm6xj/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/m3lye9x64g874m993o7cme8xl/diff/usr/share/binfmts/python3.11
/mnt/1tb_kingston/docker/overlay2/mkqex644d4mkfws0pd5z8trss/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/nm302wfbimuu3gmanjndhqkzc/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/pkzgwinuqjtydlypkr7pd2sbe/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/q9oip0481z6exvvw5fbozv5rl/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/qcbmbpqpkad8ovm25szdbjllj/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/bin/python3.12
/mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/binfmts/python3.12
/mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/lintian/overrides/python3
/mnt/1tb_kingston/docker/overlay2/vpdvn90u8vq9zre40bnmp1x7c/diff/usr/share/lintian/overrides/python3.12
/mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/wfry1kqeh4zorzyglnl58usuj/diff/usr/share/binfmts/python3.11
/mnt/1tb_kingston/docker/overlay2/y7u03gnwsnwuxdyo2l6t3fbal/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/yy27yfguuw8o9k69sbue0h19t/diff/usr/bin/python3.11
/mnt/1tb_kingston/docker/overlay2/zdoj3nqqj2jtfihxvtbsr9r0g/diff/usr/bin/python3.12
/mnt/1tb_kingston/Tekmerion/.bench/kf01b/bin/pypy3
/mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python
/mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python3
/mnt/1tb_kingston/Tekmerion/tools/no-python-shim/python3.14
/mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/steamrt4_platform_4.0.20261110.268882/files/bin/python3.13
/mnt/2tb_crucial/SteamLibrary/steamapps/common/SteamLinuxRuntime_4/var/tmp-FQ0V03/usr/bin/python3.13
/opt/android-sdk/ndk/26.1.10909125/toolchains/llvm/prebuilt/linux-x86_64/python3/bin/python3.10
/usr/bin/python3.14
/usr/lib/modules/7.4.0-5-cachyos/build/scripts/dummy-tools/python3
/usr/lib/nsight-compute/host/target-linux-x64/python/bin/python
/usr/lib/nsight-systems/host-linux-x64/python/bin/python
/usr/lib/nsight-systems/target-linux-x64/python/bin/python
/var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/app-harmony-linux-x86@6/bin/python
/var/lib/flatpak/app/ai.lmstudio.lm-studio/x86_64/stable/822145b8eadb3490a161c79ad48420c830f22824d0e1b30d50e491a60f19dbb0/files/extra/lmstudio/resources/app/.webpack/bin/extensions/backends/vendor/_amphibian/cpython3.11-linux-x86@3/bin/python3.11
/var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/25.08/a567a7c84ac71e89f5a42ccfb49b9c9ba82290878b91f76de4d70206e55d283b/files/bin/python3.13
/var/lib/flatpak/runtime/org.freedesktop.Platform/x86_64/26.08/55c0997eecae4eeeb6701b6f95c830388eee17280bb4d9e48f5e50368200188b/files/bin/python3.14
/var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/25.08/03bd027adf37e315c578c967456b03b192d1e16a78a04e18a561b060cba269e2/files/bin/python3.13
/var/lib/flatpak/runtime/org.freedesktop.Sdk/x86_64/26.08/70c90e913d4355dc4295e354e5ea9e163317782fbbf9795ece52f96079637dce/files/bin/python3.14
/var/lib/flatpak/runtime/org.gnome.Platform/x86_64/49/af178ab720e6d185f6e91327a897517a34c491cc49fd9b34f7a0e1a791d079e8/files/bin/python3.13
/var/lib/flatpak/runtime/org.gnome.Platform/x86_64/50/c82961acd1b26075a73bb98ccffcbee2f6d7ce52bbd0888bdf616b0b073e06a0/files/bin/python3.13
/var/lib/flatpak/runtime/org.gnome.Platform/x86_64/51/18d6cb3c63a9e3578f1ae8607f67c8889bce00df7d7b57b60b282a9947a3bc1a/files/bin/python3.14
/var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.10/31742ff0f905913c512ea732960bbdeffa8306dcbebca45eeee62bfed0ca03a3/files/bin/python3.13
/var/lib/flatpak/runtime/org.kde.Platform/x86_64/6.11/f13c8476b4e4a75519ad5ecb5cba0c680a7d76b7b4bd2d6b53d054dc6ea56880/files/bin/python3.13
```

## Appendix C — measurement files

- `cap_outside_wrapper.out` (358 bytes, sha256 `cdd112f6b70310f4edd1e241728353b6bc6779cf67e97d8ff4e06c10e8896c25`)
- `cap_rss_outside_wrapper.out` (899 bytes, sha256 `84e9f78b0d27a5ea4885b2a1e65b36bd853dd6e5f5e85aafa1297d9e35ff9f75`)
- `discovered_paths.txt` (30290 bytes, sha256 `a544634f1e706a06e1e4963e0f85f2d4ae8fc29a3aa4ecbbd30ab0b718430e07`)
- `host_facts.txt` (1012 bytes, sha256 `6614a50110327c9344a66634319c1dbd0def9c1252af843c9c25d24594a9db49`)
- `no_python_shim_selftest.out` (182 bytes, sha256 `fbd7780cd582edbe18b721279ef97a1c81417f91e2f960f79fb8e0ac47ae37fd`)
- `python_free_launch_selftest.out` (272129 bytes, sha256 `c45bb3592939ba55267a068d82c9a880bc221b8b381aff94db1e5c42f161e59f`)
- `resolved_targets.txt` (13192 bytes, sha256 `a7b4c59077a2a1cd8b4b5493bc1a4fa109fd49a5d1d30a827aec925aacc548fd`)
- `runtime_gate_suite.cap_cargo.out` (70256 bytes, sha256 `7725bc6476a19588c546615ee993b062f4e6c1cfe1bc68eff37a4c1a71725a43`)
- `t11_131_0_1_inventory_foundation.out` (69497 bytes, sha256 `b4d4bf86bd5356becf9b4630c47563bd4aa784ffd267c2da4ff7683abe408c66`)
- `t11_131_9_port_parity.out` (69571 bytes, sha256 `eb83122ee73a3ceeb4015a01c4f6c19455033fe14b8c7287839d5f705b911cc9`)
- `t11_132_1_gate_test.out` (69488 bytes, sha256 `ba44963516bbd752513750afcd8db9785a9b7d4a716d75507372e0bbf52b3de5`)
- `t11_132_4_port_acceptance.out` (69584 bytes, sha256 `5f61b3c343556fc199b2cb1b6279b4317f291ca92cb59487b7f72606367ef97f`)
- `t11_132_5_python_independence.out` (69571 bytes, sha256 `c5be3ba4f2513161b8a96ca975885bacd2a4b8af69ef276cc9f361764eb3e057`)

## Validation commands (post-receipt, verbatim)

```text
$ target/debug/python_runtime_gate --root . --list-exceptions
PYTHON_RUNTIME_GATE_OK files=67 lines=12683 exceptions=0
$ target/debug/port_inventory --root . --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621522 markdown_bytes=51581
$ target/debug/port_acceptance --root . --check
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162525 markdown_bytes=56278
$ target/debug/port_parity --root . --check
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025932 markdown_bytes=70569
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=98671 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/receipt_lint research/receipts
REFUSED receipts/t11_139_admission_official_eval_and_apply.md
  127: [untracked-but-tracked:research/receipts/t11_138_admission_transaction.json] `research/receipts/t11_138_admission_transaction.json`, untracked working-tree
receipt_lint: 1 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The single `receipt_lint` offender is pre-existing and unrelated: line 127 of
`t11_139_admission_official_eval_and_apply.md` says the transaction file is an
"untracked working-tree file" while `git ls-files --error-unmatch
research/receipts/t11_138_admission_transaction.json` succeeds (the same text
exists in `git show HEAD:research/receipts/t11_139_admission_official_eval_and_apply.md`).
This receipt's new files carry zero offences (receipt_lint scanned them for
quality and found none); the unrelated receipt was not edited out of scope.

TODO index regenerated after the `TODO.md` progress line:

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2163981 B) and research/todo-index.md (1297826 B); total=3671 open=2072 done=1599 active=117 open_backlog=1955 archive=1599
```

## 4.3 Cgroup-scope configuration (`cap_rss.sh`)

`tools/cap.sh` (per-process `RLIMIT_AS`, flock, setsid, `/proc` sampling, group
kill) was verified both inside the sandbox and outside wrapping the wrapper
(§4.1). `tools/cap_rss.sh` uses `systemd-run --user --scope` for the aggregate
cgroup v2 `memory.max`; because the sandbox deliberately hides host user-systemd
and D-Bus IPC, running it inside is refused cleanly and the command does not run
(the failure is reported, not hidden):

```text
$ tools/python_free_launch.sh -- tools/cap_rss.sh --timeout 120 1G -- /bin/sh -c 'echo should_not_run'
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=85 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
Failed to connect to user scope bus via local transport: No such file or directory
cap_rss.sh: REFUSE: cgroup v2 scope did not start or verify (systemd-run rc=1); command not run
cap.sh: group=45 rc=3 sampled_group_peak_rss_kb=10668 max_process_vmhwm_kb=6204 elapsed_s=0.065 rlimit_as=disabled
```

The working configuration preserves both Python masking and the aggregate cap:
run `cap_rss.sh` in the supervising process around the wrapper (the wrapper and
its children inherit the verified scope cgroup):

```bash
tools/cap_rss.sh --timeout 120 1G -- tools/python_free_launch.sh -- /bin/sh -c 'echo cap_rss_outside_wrapper_ok; test ! -x /usr/bin/python3.14 && echo masked_ok'
```

```text
cap.sh: preflight memory available_gb=85 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
cap_rss_outside_wrapper_ok
masked_ok
cap.sh: group=3241829 rc=0 sampled_group_peak_rss_kb=284692 max_process_vmhwm_kb=281840 elapsed_s=1.121 rlimit_as=disabled
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p3241854-i53538198.scope rss_cap_bytes=1073741824 rss_cap=1G rc=0 memory.max=1073741824 memory.swap.max=0 memory.peak_bytes=307228672 memory.peak_kb=300028 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
```

Saved in `..._measurements/cap_rss_outside_wrapper.out` (sha256
`84e9f78b0d27a5ea4885b2a1e65b36bd853dd6e5f5e85aafa1297d9e35ff9f75`). This configuration is documented in `tools/no-python-shim/README.md`
and `AGENTS.md` §11.
