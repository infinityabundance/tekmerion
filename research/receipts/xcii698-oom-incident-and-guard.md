# XCII.698 — host OOM incident at 2026-12-16 21:17 UTC and cap guard hardening (T11.112.1)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `82494bfe3c63538c2953e5f7a4d8ba214243a338` (short `82494bf`)
- **Scope:** Record the host kernel OOM incident at 2026-12-16 21:17:33 UTC
  verbatim, analyse the cause with explicit uncertainty, record what work the
  incident disrupted, and harden `tools/cap.sh` with a single heavy-session lock
  and a memory-availability preflight plus a bounded `tools/cap_cargo.sh`
  helper. No Rust source, `Cargo.toml`, coverage row, canonical ledger, or
  historical receipt/experiment was edited. The human-proof trees were not
  opened; they remained locked mode `0000` and the exposure log stayed at 0
  lines. Nothing was committed, pushed, tagged, merged, or published.

## 1. Incident evidence (verbatim)

### 1.1 Kernel OOM killer / journal

Command:

```text
journalctl --since "2026-12-16 21:17:20" --until "2026-12-16 21:17:45" --no-pager 2>&1 | grep -E 'kswapd0 invoked oom-killer|user@1000.service|app-dev.zed.Zed|oom-kill:|Out of memory: Killed process|oom_reaper:|Failed with result|Mem-Info:|active_anon:13113746|Node 0 active_anon|Free swap|Total swap|\[ 176401\]|\[  98627\]|\[  98662\]|\[  98663\]'
```

Output:

```text
Dec 16 21:17:33 vanir kernel: kswapd0 invoked oom-killer: gfp_mask=0xcc0(GFP_KERNEL), order=0, oom_score_adj=0
Dec 16 21:17:33 vanir systemd[1]: user@1000.service: The kernel OOM killer killed some processes in this unit.
Dec 16 21:17:33 vanir systemd[1857]: app-dev.zed.Zed@70f21ebfdd9e49c0a23cc071664a7daf.service: The kernel OOM killer killed some processes in this unit.
Dec 16 21:17:33 vanir kernel: Mem-Info:
Dec 16 21:17:33 vanir kernel: active_anon:13113746 inactive_anon:4653515 isolated_anon:0
Dec 16 21:17:33 vanir kernel: Node 0 active_anon:52454984kB inactive_anon:18614060kB active_file:59252kB inactive_file:63612kB unevictable:696kB isolated(anon):0kB isolated(file):0kB mapped:565892kB dirty:0kB writeback:0kB shmem:361020kB shmem_thp:0kB shmem_pmdmapped:0kB anon_thp:5240832kB kernel_stack:23456kB pagetables:551548kB sec_pagetables:8604kB all_unreclaimable? no Balloon:0kB gpu_active:0kB gpu_reclaim:0kB
Dec 16 21:17:33 vanir kernel: Free swap  = 0kB
Dec 16 21:17:33 vanir kernel: Total swap = 131563516kB
Dec 16 21:17:33 vanir kernel: [ 176401]  1000 176401 67745728 15037961 15017458    16531      3972 367857664 30396035           200 zed-editor
Dec 16 21:17:33 vanir kernel: [  98627]  1000 98627    82001     6078     5502      576         0   192512        0           200 cargo
Dec 16 21:17:33 vanir kernel: [  98662]  1000 98662   776573   492433   488690     3743         0  4509696        0           200 rustc
Dec 16 21:17:33 vanir kernel: [  98663]  1000 98663   760041   480576   476849     3727         0  4411392        0           200 rustc
Dec 16 21:17:33 vanir kernel: oom-kill:constraint=CONSTRAINT_NONE,nodemask=(null),cpuset=/,mems_allowed=0,global_oom,task_memcg=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@70f21ebfdd9e49c0a23cc071664a7daf.service,task=zed-editor,pid=176401,uid=1000
Dec 16 21:17:33 vanir kernel: Out of memory: Killed process 176401 (zed-editor) total-vm:270982912kB, anon-rss:60069832kB, file-rss:66124kB, shmem-rss:15888kB, UID:1000 pgtables:359236kB oom_score_adj:200
Dec 16 21:17:40 vanir kernel: oom_reaper: reaped process 176401 (zed-editor), now anon-rss:0kB, file-rss:0kB, shmem-rss:15872kB
Dec 16 21:17:40 vanir systemd[1857]: app-dev.zed.Zed@70f21ebfdd9e49c0a23cc071664a7daf.service: Failed with result 'oom-kill'.
Dec 16 21:17:40 vanir systemd[1857]: app-dev.zed.Zed@70f21ebfdd9e49c0a23cc071664a7daf.service: Consumed 2d 12h 18min 23.696s CPU time over 2d 15h 6min 16.777s wall clock time, 87.4G memory peak, 120.2G memory swap peak.
```

### 1.2 XCII.697 session ledger and logs around the OOM

```text
$ grep -E '3923356|901\.026' .bench/xcii697/sessions.jsonl
{"elapsed_s":901.026,"epoch_s":1797454833,"group":4185184,"max_process_vmhwm_kb":298268,"rc":124,"sampled_group_peak_rss_kb":298268}
{"elapsed_s":40.789,"epoch_s":1797455703,"group":69490,"max_process_vmhwm_kb":441572,"rc":0,"sampled_group_peak_rss_kb":3923356}

$ tail -1 .bench/xcii697/sessions.jsonl
{"elapsed_s":3.198,"epoch_s":1797455841,"group":97024,"max_process_vmhwm_kb":71556,"rc":0,"sampled_group_peak_rss_kb":79812}

$ grep '^cap.sh:' .bench/xcii697/fulltest.log
cap.sh: group=69490 rc=0 sampled_group_peak_rss_kb=3923356 max_process_vmhwm_kb=441572 elapsed_s=40.789

$ cat .bench/xcii697/fulltest.final.log
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)

$ stat -c '%n mtime=%y size=%s' .bench/xcii697/fulltest.final.log .bench/xcii697/fulltest.log .bench/xcii697/sessions.jsonl
.bench/xcii697/fulltest.final.log mtime=2026-12-16 21:17:27.172602403 +0000 size=60
.bench/xcii697/fulltest.log mtime=2026-12-16 21:15:03.329044515 +0000 size=229382
.bench/xcii697/sessions.jsonl mtime=2026-12-16 21:17:21.682658387 +0000 size=8851

$ date -u -d @1797455703 '+%Y-%m-%d %H:%M:%S UTC'
2026-12-16 21:15:03 UTC
$ date -u -d @1797454833 '+%Y-%m-%d %H:%M:%S UTC'
2026-12-16 21:00:33 UTC
$ date -u -d @1797455841 '+%Y-%m-%d %H:%M:%S UTC'
2026-12-16 21:17:21 UTC
```

The capped full-suite run (`group=69490`) completed at 21:15:03 with
`sampled_group_peak_rss_kb=3923356` and `elapsed_s=40.789`. The 901.026 s
session (`group=4185184`) ended at 21:00:33 with `rc=124`. The last ledger
record is at 21:17:21; there is no ledger record after 21:17:21. At 21:17:27
`fulltest.final.log` contains only the `Compiling tekmerion v0.5.6` line, with
no `cap.sh:` footer line. The kernel OOM report at 21:17:33 lists `cargo`
(pid 98627) and two `rustc` processes (pids 98662, 98663) alongside
`zed-editor` (pid 176401).

### 1.3 Host memory at investigation time

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          32          79           0          12          92
Swap:            125           8         117

$ swapon --show
NAME       TYPE        SIZE USED PRIO
/dev/zram0 partition 125.5G 8.4G  100
```

At investigation time `free -g` reports total 125 GiB, available 92 GiB, and
swap usage had dropped to 8 GiB used / 117 GiB free (8.4G on `/dev/zram0`),
whereas the OOM report recorded `Free swap = 0kB` of `Total swap =
131563516kB`.

## 2. Root-cause analysis and honest uncertainty

- At 2026-12-16 21:17:33 UTC the kernel OOM killer fired
  (`kswapd0 invoked oom-killer`), with `global_oom` in the user systemd slice
  and `task_memcg` under
  `app-dev.zed.Zed@70f21ebfdd9e49c0a23cc071664a7daf.service`.
- The OOM killer selected process 176401 (`zed-editor`, `oom_score_adj:200`,
  `total-vm:270982912kB`, `anon-rss:60069832kB`) as the victim; systemd
  reported the Zed service consumed `87.4G memory peak, 120.2G memory swap
  peak`. The kernel's task table also shows `cargo` (pid 98627) and two `rustc`
  processes (pids 98662, 98663) alive at the moment of the OOM.
- A raw (uncapped) `cargo test` start immediately before the OOM is strongly
  suggested by: `fulltest.final.log` mtime 21:17:27 containing only
  `Compiling tekmerion v0.5.6`, no `cap.sh:` summary/footer line, and no
  session-budget ledger record after 21:17:21. A capped/finished command would
  have emitted a `cap.sh: group=...` line and a ledger record (unless killed
  first by the host OOM, which is consistent with the raw run also not being
  wrapped by `cap.sh`).
- **Honest uncertainty:** the kernel selected `zed-editor` (the largest RSS
  process, with `oom_score_adj:200`), not `cargo` or `rustc`. The evidence does
  not prove the test launch caused the OOM or prove how much memory the test
  compile would have consumed; the uncapped/parallel test launch was a
  contributing pressure factor and lacked the cap/ledger guard, while the
  editor's large RSS was the immediate victim selected by the kernel.
- No proof build was running at 21:17: the ledger's last proof-scale session
  (`group=4185184`) ended at 21:00:33 with `rc=124`; after the full-suite
  session ended at 21:15:03 the ledger records only short sessions ending by
  21:17:21 (`elapsed_s=3.198`, `sampled_group_peak_rss_kb=79812` last line),
  and no ledger record exists after 21:17:21. (The affected `zed-editor`
  process itself had accumulated a large RSS over its long lifetime; the OOM
  dump shows total active_anon around 52 GiB across the host.)

## 3. What the OOM disrupted

- T11.108.6 (typed relational / constant-time obligation layer and
  development-corpus instance) had uncommitted work in progress when the host
  OOM incident occurred at 21:17.
- That work was later completed and committed in XCII.697; see
  `research/receipts/xcii697-relational-constant-time.md` and commit
  `16acdcb` (`T11.108.6 done: relational constant-time layer and dev-corpus
  instance`). The XCII.697 receipt records its own OOM-incident context and
  says the completion was run after the incident under explicit 6G caps with
  single build job and single test thread, with no cap fired.
- This receipt is the separately requested incident + prevention record
  (XCII.698 / T11.112.1) for that event.

## 4. Changes

### 4.1 `tools/cap.sh` — single heavy-session lock

- At most one capped heavy session runs at a time for this repository. The
  wrapper creates `.bench/` if needed and uses `flock -n 9` on the stable file
  `.bench/.heavy.lock` (fd 9). A second concurrent invocation refuses before
  launching the command with exit status `75` and stderr message starting
  `cap.sh: heavy-session lock busy: ...; refusing to launch (one heavy session
  at a time)`.
- If `flock` is unavailable (checked with `command -v flock`) or the test-only
  hook `CAP_GUARD_FORCE_MKDIR_LOCK=1` is set, the wrapper falls back to atomic
  `mkdir .bench/.heavy.lock.d` with a `pid` file. A lock directory whose PID is
  not alive is treated as stale and removed; a live PID refuses with exit 75.
  The lock is released by an EXIT trap (`flock -u 9` plus fd close, or removal
  of the lock directory only when its `pid` equals this shell's PID).
- The lock fd is closed in the launched child and in the internal sampler /
  watchdog subshells (`exec 9>&-`), so descendants cannot keep the lock alive
  after the wrapper exits.
- Nested `cap.sh` invocations invoked by the already-active capped tree (for
  example `cap.sh -- sealed_capture.sh`, whose inner calls also use `cap.sh`)
  detect the outer owner via `TEKMERION_CAP_LOCK_OWNER_PID`/
  `TEKMERION_CAP_LOCK_REPO` plus an ancestor check and reuse the outer session
  lock instead of opening a second session; a separate concurrent invocation
  still refuses. `CAP_GUARD_OVERRIDE=1` does not bypass this lock.

### 4.2 `tools/cap.sh` — preflight memory refusal

- Before launching, the wrapper reads available memory from `free -g` (or the
  test mock command named by `CAP_GUARD_FREE`, invoked with `-g`, mirroring
  `tools/mem_guard.sh`'s `MEMGUARD_FREE`), falling back to
  `/proc/meminfo` `MemAvailable` if needed.
- If available is below 3 × the requested cap (the same safety factor as
  AGENTS.md §7a and `tools/mem_guard.sh`), the wrapper refuses with exit status
  `3` and clear stderr before launching; the command does not run. If
  available memory cannot be determined, it also fails closed with exit 3.
- Every decision is printed on stderr as a separate line, for example:
  `cap.sh: preflight memory available_gb=92 requested_cap_kb=524288 required_available_kb=1572864 safety_factor=3 verdict=allow override=0`
  (or `verdict=refuse`, `verdict=override_allow`). The existing final summary
  line `cap.sh: group=... rc=... sampled_group_peak_rss_kb=...
  max_process_vmhwm_kb=... elapsed_s=...` is unchanged and still the only
  `cap.sh: group=` line.
- `CAP_GUARD_OVERRIDE=1` is a documented test-only override of the memory
  preflight; when used, the preflight line records `override=1` and a warning
  is printed. It does not affect the lock or the RLIMIT_AS cap.

### 4.3 `tools/cap_cargo.sh` — bounded cargo wrapper

- New documented helper:
  `tools/cap_cargo.sh [--timeout <secs>] <MEM> -- cargo <subcommand> [args...]`.
- It exports process-local defaults unless the caller explicitly set them
  non-empty: `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`,
  `CARGO_BUILD_JOBS=1`, `RUST_TEST_THREADS=1`, then `exec`s `tools/cap.sh` with
  the same arguments, so cargo runs under the lock, memory preflight,
  RLIMIT_AS, group timeout and optional `TEKMERION_CAP_LEDGER`. It does not edit
  `Cargo.toml` or any global cargo configuration.
- Example used in verification:
  `TEKMERION_CAP_LEDGER=... tools/cap_cargo.sh --timeout 300 6G -- cargo test --offline --test readme_release_identity`.

### 4.4 New tests

- `tests/cap_preflight.sh`: deterministic mocked-`free` checks for sufficient
  memory allow, low-memory refusal (exit 3, command not launched), exact 3×
  boundary allow/refuse, test-only override behavior, record of verdict.
- `tests/cap_heavy_lock.sh`: concurrent lock busy refusal (exit 75, message,
  second command not launched), lock release after the holder, nested
  invocation reuse, mkdir fallback stale-PID cleanup, and mkdir fallback busy
  refusal/release.
- Existing `tests/cap_group_kill.sh` and `tests/mem_guard.sh` remain green.

## 5. Tests and verification (exact commands/outputs)

All capped test commands below used
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii698/sessions.jsonl`.

### 5.1 `tests/cap_preflight.sh`

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii698/sessions.jsonl tests/cap_preflight.sh
PASS: case 1: available=108G cap=12G -> allow and command ran
PASS: case 2: available=20G cap=12G -> refuse (exit 3), command not run
PASS: case 3: available=36G == 3x cap=12G -> allow
PASS: case 4: available=35G < 3x cap=12G -> refuse
PASS: case 5: available=20G cap=12G CAP_GUARD_OVERRIDE=1 -> override_allow
PASS: case 6: available=108G cap=12G CAP_GUARD_OVERRIDE=1 -> allow override=1

cap_preflight tests: 6 passed, 0 failed
ALL PASS
```

### 5.2 `tests/cap_heavy_lock.sh`

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii698/sessions.jsonl tests/cap_heavy_lock.sh
PASS: case A: concurrent cap.sh refused before launch (rc=75)
PASS: case A: first session completed normally (rc=0)
PASS: case B: lock released after command, next cap.sh allowed
PASS: case C: nested cap.sh allowed under the outer active session
PASS: case D: mkdir fallback removed stale lock (dead pid 157558) and ran
PASS: case E: mkdir fallback refused concurrent session (rc=75)
PASS: case E: mkdir lock released after holder completed

cap_heavy_lock tests: 7 passed, 0 failed
ALL PASS
```

### 5.3 Existing cap group-kill and mem_guard controls

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii698/sessions.jsonl tests/cap_group_kill.sh
cap.sh: preflight memory available_gb=92 requested_cap_kb=524288 required_available_kb=1572864 safety_factor=3 verdict=allow override=0
Out of memory during evaluation.
Terminated                 sleep 300
cap.sh: TIMEOUT after 3s; process group 157952 signalled (TERM then KILL)
cap.sh: group=157952 rc=124 sampled_group_peak_rss_kb=10888 max_process_vmhwm_kb=6440 elapsed_s=4.030
CONTROL cap_rc=124
CONTROL parent_pid=157952 child_pid=157954
CONTROL recorded:
CONTROL   CHILD_STATUS=2
CONTROL   PARENT_SLEEPING=157952
CONTROL   PARENT_TERM=143
CONTROL alive_after=0
CONTROL ps_after:
    PID    PGID STAT COMMAND
CONTROL PASS

$ tests/mem_guard.sh
PASS: case 1: available=108G build -> allow, chosen_gb=12
PASS: case 2: available=10G lemma (needs 18G) -> refuse, exit 3
PASS: case 3: available=1200G --cap 64G -> chosen_gb=32 (capped)
PASS: case 4: available=108G full avg10=42% -> allow with warning

mem_guard tests: 4 passed, 0 failed
ALL PASS
```

### 5.4 Bounded cargo helper verification

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii698/sessions.jsonl tools/cap_cargo.sh --timeout 300 6G -- cargo test --offline --test readme_release_identity
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=92 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Finished `test` profile [optimized] target(s) in 0.00s
     Running tests/readme_release_identity.rs (target/debug/deps/readme_release_identity-8082e55777c153ab)

running 3 tests
test readme_coverage_ledger_matches_summary_and_csv ... ok
test readme_ledger_counts_equal_coverage_csv ... ok
test readme_names_the_cargo_version_as_the_published_release ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=158206 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
```

### 5.5 Python suites

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 117 tests in 18.955s

OK
```

```text
$ python3 -m unittest discover -s tools -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 66 tests in 5.264s

OK
```

### 5.6 Session-budget footer

The session-budget tool was run with the ledger and this receipt:

```text
$ python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii698/sessions.jsonl --receipt /mnt/1tb_kingston/Tekmerion/research/receipts/xcii698-oom-incident-and-guard.md
kernel_sessions=12 elapsed_s=7.303 max_session_s=4.030 nonzero_rc=1
```

The generated footer appears at the end of this receipt.

### 5.7 Proof tree lock and exposure log

```text
$ python3 tools/proof_access.py status | grep -E '"content_read"|"dirs"|"files"|"locked"'
"content_read": false,
    "dirs": 7,
    "files": 1393
  "locked": true,
      "dirs": 2,
      "files": 362,
      "locked": true,
      "dirs": 2,
      "files": 357,
      "locked": true,
      "dirs": 3,
      "files": 674,
      "locked": true,

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

### 5.8 Receipt lint

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 6. Limitations and future rule

- The heavy-session lock is a repo-local advisory file lock under `.bench/`
  (`.bench/.heavy.lock`, or `.bench/.heavy.lock.d` in the fallback). It
  coordinates only processes that go through `tools/cap.sh` / `tools/cap_cargo.sh`
  in this checkout/user; it cannot stop a raw `cargo test`, a direct OCaml/HOL
  invocation, an editor/process not using `cap.sh`, another clone, or another
  host user. The mkdir fallback has inherent check/cleanup race windows; its
  stale-PID cleanup is best-effort.
- The memory preflight reads host-wide available memory (`free -g` whole GiB or
  `/proc/meminfo` MemAvailable), uses the 3× rule, and does not model PSI
  memory pressure (use `tools/mem_guard.sh` for pressure) or future allocation
  growth. `CAP_GUARD_OVERRIDE=1` is intended only for tests and is an
  environment-level bypass if misused. RLIMIT_AS remains per-process; the tree
  aggregate is still not capped (only the lock plus timeout limit concurrent
  tree sprawl), so a command that spawns unbounded children is still bounded
  by `CARGO_BUILD_JOBS=1` / `RUST_TEST_THREADS=1` defaults in `cap_cargo.sh`
  rather than a cgroup.
- The incident's largest-RSS victim was `zed-editor`, which systemd reports as
  having reached `87.4G memory peak, 120.2G memory swap peak`; `cap.sh` cannot
  prevent an editor memory leak or an OOM victim chosen by the kernel from an
  editor that does not use `cap.sh`.
- Future rule: every heavy command goes through `tools/cap.sh` (prefer
  `tools/cap_cargo.sh` for cargo), one at a time, with `CARGO_PROFILE_DEV_DEBUG=0
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1` defaults,
  recorded via `TEKMERION_CAP_LEDGER`; check `free -g` / `tools/mem_guard.sh`
  before long runs; never run a raw uncapped/parallel test or proof build.

## 7. Changed/new files

Modified:
- `tools/cap.sh` (single heavy-session lock + memory preflight + docs)

New:
- `tools/cap_cargo.sh`
- `tests/cap_preflight.sh`
- `tests/cap_heavy_lock.sh`
- `research/receipts/xcii698-oom-incident-and-guard.md` (this receipt)

Not modified: `TODO.md`, `research/decisions/**`, historical receipts,
historical experiment dirs, `research/axis-a/coverage.csv`, canonical ledgers,
`README.md`, `CHANGELOG.md`, `Cargo.toml`, Rust sources, proof trees, exposure
log.

## 8. Repository state

```text
$ tools/receipt_state.sh
base=82494bfe3c63538c2953e5f7a4d8ba214243a338 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=12 elapsed_s=7.303 max_session_s=4.030 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
