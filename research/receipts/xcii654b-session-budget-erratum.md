# XCII.654b — session-budget erratum for XCII.632 / 637 / 638

Task **P0** companion to `research/receipts/xcii654-freeze-harness.md`.
Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`; no commit, push,
tag or branch change. Historical receipts
`research/receipts/xcii632-montmul-terminal-carry.md`,
`research/receipts/xcii637-montmul-top-carry.md` and
`research/receipts/xcii638-montmul-width9.md` were **not rewritten**. This file
records only what is derivable from the persisted receipts and scratch logs.

## 1. Why this erratum exists

The earlier review noted that the budget was overrun without recorded session
counts or wall-clock totals, and that the receipts omitted a wall-clock total.
At the time of XCII.632/637/638 `tools/cap.sh` printed only
`group=… rc=… sampled_group_peak_rss_kb=… max_process_vmhwm_kb=…`; it recorded
neither per-session elapsed time nor timestamps. From this task onward
`tools/cap.sh` appends `elapsed_s=…`, can append a JSONL record to
`TEKMERION_CAP_LEDGER`, and `tools/session_budget.py` writes the automatic
receipt footer

```text
<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=<n> elapsed_s=<sum 3dp> max_session_s=<n> nonzero_rc=<n>
<!-- END TEKMERION_HARNESS_SESSIONS -->
```

## 2. Method (read-only, from stored bytes)

1. Extract every `cap.sh: group=<pid> rc=<rc> sampled_group_peak_rss_kb=<n>
   max_process_vmhwm_kb=<n>` line from the three historical receipts and from
   every regular file under `.bench/xcii632`, `.bench/xcii637`,
   `.bench/xcii638` (text read with errors ignored).
2. Count raw line occurrences and **unique group IDs**. Each `cap.sh`
   invocation starts `setsid` in a new session whose PGID is the recorded group;
   within a round the unique PGIDs are the persisted invocation count. Raw line
   counts are higher when a line is copied into several logs (e.g.
   `sealed.compile.log` copied into the capture transcript/run output) or quoted
   twice in a receipt.
3. Compare the unique group sets from the receipt text and from the scratch
   logs. Receipt-only groups are transcribed terminal lines; log-only groups are
   persisted invocations not listed in the receipt.
4. For wall-clock bounds, use file mtimes only. Cap-bearing log mtime spans and
   whole-scratch regular-file spans (using `find -type f`, which does not follow
   symlinks) are reported as **file-write brackets**, not as session durations.
   No per-session timestamps or durations exist in the stored logs.

Caveats that make every persisted count a **lower bound**:

* XCII.632's receipt explicitly discloses earlier exploratory groups emitted to
  the terminal and not persisted; they are not individually recoverable.
* `tools/sealed_capture.sh` builds each unit with `cap.sh` compile and link
  steps and a `cap.sh` kernel run. The link step's stderr was redirected to
  `/dev/null`, so its `cap.sh:` summary was never persisted; each sealed capture
  therefore had at least one additional capped session not present in these
  counts.
* A cap group that was logged in a scratch file but omitted from the receipt
  list is counted here as a persisted session; it is still not a timing record.

## 3. Recovered counts

| round | receipt raw `cap.sh:` mentions | receipt unique groups | log raw `cap.sh:` lines | log unique groups | receipt-only groups | log-only groups | known distinct groups |
|---|---:|---:|---:|---:|---:|---:|---:|
| XCII.632 | 16 | 15 | 26 | 25 | 0 | 10 | 25 persisted (+ receipt-disclosed unpersisted groups, not enumerated) |
| XCII.637 | 31 | 29 | 41 | 34 | 2 | 7 | 36 (34 persisted + 2 terminal transcribed) |
| XCII.638 | 4 | 3 | 4 | 3 | 0 | 0 | 3 persisted (+ at least the silenced link step) |

### XCII.632

* Persisted log files with `cap.sh:` lines: 15 files, 26 raw lines, 25 unique
  groups.
* Receipt contains 16 raw mentions / 15 unique groups (`group=2321753` is
  quoted twice: in the main list and again as the non-regression wrapper line).
* Log-only persisted groups (10) not listed in the receipt:
  `2128820, 2128894, 2128974, 2153159, 2153232, 2153314, 2209097, 2209170,
  2209249, 2320232`.
* Receipt-disclosed but unpersisted exploratory groups (`2120…` etc. in
  XCII.632 §"Budget disclosure") are **not recoverable as individual sessions**
  and are not invented here.

### XCII.637

* Persisted log files with `cap.sh:` lines: 31 files, 41 raw lines, 34 unique
  groups.
* Receipt contains 31 raw mentions / 29 unique groups. Two groups are
  receipt-only transcriptions of terminal lines that were never persisted to a
  log: `3693332, 3789346`.
* Log-only persisted groups (7) not listed in the receipt:
  `3113068, 3550265, 3693840, 3709173, 3729428, 3748904, 3789621`.
* Known distinct cap invocations recoverable from stored material: 36 (34
  persisted + 2 transcribed).

### XCII.638

* Persisted log files with `cap.sh:` lines: 4 files, 4 raw lines, 3 unique
  groups:
  `3816034` (sealed compile), `3816184` (kernel n=9 run), `3845029`
  (non-regression). `3816184` appears in both `verdict.transcript` and
  `recur_n9_full.run.out`; `3816034` appears once in `sealed.compile.log`.
* Receipt contains 4 raw mentions / the same 3 unique groups; no log-only or
  receipt-only groups.
* The sealed-capture link step (which runs through `cap.sh` with its stderr
  redirected to `/dev/null`) is known to have happened (the capture produced
  `sealed.exe`) but its PGID is not persisted; at least 4 capped invocations
  occurred for the logged work, of which 3 are recoverable by ID.

## 4. Wall-clock time

**Per-session elapsed time and timed total harness wall time are not
recoverable from stored logs.** The historical `cap.sh` did not emit
`elapsed_s`, and no stored log contains a start/end timestamp, duration, or
per-session time. The only persisted time evidence is file mtime:

| round | cap-bearing log mtime bracket (UTC) | cap-log span s | scratch regular-file mtime bracket (UTC) | scratch span s |
|---|---|---:|---|---:|
| XCII.632 | `2026-12-15T04:53:00Z` → `2026-12-15T05:28:49Z` | `2149.072` | `2026-12-15T04:07:32Z` → `2026-12-15T12:20:02Z` (last is a later `__pycache__`; last non-pycache file `05:28:49Z`) | `29550.030` (excluding the later pycache: `4876.853`) |
| XCII.637 | `2026-12-15T10:05:22Z` → `2026-12-15T14:08:39Z` | `14596.400` | `2026-12-15T09:57:28Z` → `2026-12-15T14:08:39Z` | `15070.836` |
| XCII.638 | `2026-12-15T14:11:16Z` → `2026-12-15T14:29:29Z` | `1092.946` | `2026-12-15T14:11:11Z` → `2026-12-15T14:29:29Z` | `1098.088` |

These spans bound when files were written, not how long capped sessions ran:
they include gaps between commands, later edits, and overwrites. They are not
substitutes for the missing `elapsed_s`. Explicitly: **elapsed time not
recoverable from stored logs**.

## 5. Forward requirement and scope

* Future receipts must set `TEKMERION_CAP_LEDGER=<file>` for the round, run
  capped commands with that environment, and include the automatic footer from
  `tools/session_budget.py --ledger <file> --receipt <receipt>`:
  `kernel_sessions=<n> elapsed_s=<sum> max_session_s=<n> nonzero_rc=<n>`.
* The ledger counts every capped harness invocation (compile, link, kernel run,
  retry); `sealed_capture.sh`'s `retried=` line remains the kernel-attempt
  source.
* No historical receipt was edited. No new kernel run, coverage claim or
  coverage/evidence-ledger cell changed in this task. All numbers above were
  extracted from the existing files under `.bench/xcii632`,
  `.bench/xcii637`, `.bench/xcii638` and the three historical receipts.
