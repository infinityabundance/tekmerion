# XCII.773 — T11.120.1 attempt-2 final memory-limited kernel re-execution (23G host-safe cap; no verdict: resource limit)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`; git operations (commit/push) are left to the orchestrator
  and none were run here.
- supersedes: []
- superseded_by: null

Repository state recorded with `sh tools/receipt_state.sh` before this receipt
was added:

```text
base=d6430d590580837c39b05ac47f027cc2f9eaa0f5 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

Base commit: `d6430d590580837c39b05ac47f027cc2f9eaa0f5`.

## 1. Summary

- **28G was not runnable and was not run.** At preregistration
  `MemAvailable` was `73,846,900` kB (`~70.43 GiB`; `free -g` available=`70G`),
  below the repository 3x rule requirement `3 x 28G = 84G`.
  `tools/mem_guard.sh --cap 28G` returned `verdict=refuse` (`rc=3`). The
  guard-recommended host-safe maximum was
  `floor(MemAvailable_bytes / 3) = 23 GiB`; `tools/mem_guard.sh --cap 23G`
  returned `verdict=allow` (`rc=0`). The final preregistration froze the exact
  cap at **23G**.
- **Decision and tooling.** Added `research/decisions/0025-attempt2-final-memory-cap.md`
  (per-run authorization, hard maximum 28G, machine line
  `authorized-max-gb: 28`, default 6G and normal 16G maximum unchanged).
  Extended `tools/cap_rss.sh` so caps above 16G up to the hard 28G ceiling are
  permitted only with `--decision <record>` authorizing them (fail-closed for
  >28G, invalid limits, missing/malformed decision records), and added
  `--rss-log <path>` which runs a 1-second `memory.current` sampler inside the
  verified scope. Added `tools/rss_sampler.py` (sampler + summariser).
  `tools/cap.sh` bytes are unchanged.
- **Preregistration before the run.** Created and OTS-stamped
  `research/sealed/reserve3/attempt2/reexecution/final/preregistration.json`
  (18,331 B, sha256
  `8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666`), `.ots`
  945 B sha256
  `32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8`;
  `ots info` reports the same file hash. The 28G/3x accounting, exact 23G cap,
  `MemorySwapMax=0`, `OOMPolicy=continue`, wall-clock limits, exact command,
  answer hash/size (hash only), historical driver/adjudicator/freeze digests,
  RSS sampling plan and one-run outcome policy are frozen there.
- **One final run executed.** Exact preregistered command run once sequentially:
  `rc=5`, wall `317.518 s`. The kernel process aborted `rc=134` with
  `Fatal error: allocation failure during minor GC`; the adjudicator was invoked
  and rejected with `ProcessFailed { code: Some(134) }` (`adjudicator rc=1`).
  No `CheckedVerdict`, verdict, residual or conclusion was produced.
- **Memory:** cgroup `memory.max=24,696,061,952` B (23G), `memory.swap.max=0`,
  `memory.peak_bytes=24,507,756,544` B (`memory.peak_kb=23,933,356`, 22.8246
  GiB; 188,305,408 B below `memory.max`), `memory.events`: `max=0`, `oom=0`,
  `oom_kill=0`, `oom_group_kill=0`. The cgroup RSS cap **did not fire**; the
  binding limit was the address-space `RLIMIT_AS` at 23G imposed by the
  outer/capture/inner `cap.sh --cap 23G` (kernel `VmHWM=23,852,224 kB` =
  24,424,677,376 B), matching the OCaml allocation-failure abort.
- **1-second RSS sampling:** 319 samples (`rss_sampler_rc=0`), interval 1.0 s.
  Curve: 11,124,736 B at t=0, 6 GiB at 64 s, 12 GiB at 75 s, 16 GiB at 82 s,
  20 GiB at 89 s, 22 GiB at 101 s, then a plateau at ~24.50 GB (22.8 GiB)
  through 316 s (plateau slope 3,034 B/s = 0.0029 MiB/s; levelling). Overall
  slope 79.71 MB/s is the initial ramp; tail slope −23.69 MB/s is the final
  sample after the child exited.
- **Outcome label:** `no verdict: resource limit` (`outcome_class: failed`,
  not refused and not a failure of the target; target remains spent; no new
  attempt claimed). No retry, no second cap, no second target, no
  constructor/verifier/answer change. No coverage/admission/reserve ledger was
  modified.

## 2. Files changed / created (bytes + SHA-256)

| File | Bytes | SHA-256 |
|---|---:|---|
| `research/decisions/0025-attempt2-final-memory-cap.md` | 6,618 | `1ec6e5a69a4d13838cc363352a186ad993758c7c7915399c10ecbfbccd5b13ec` |
| `tools/cap_rss.sh` (modified) | 16,073 | `222e554b0091c7d60fa31f7dcfea4c706a8807f53dd81daceb78d95d503882b6` |
| `tools/rss_sampler.py` (new) | 8,772 | `b414ea0c37a3eaf8041eb6016827b29094fe1f218d53274ded690e82e5363cc8` |
| `tests/test_cap_rss.py` (modified) | 18,173 | `b46cbbccb40d19ff11f855a80e182e563e508b77e1005e3d3f586c39ea4a2e1a` |
| `tests/test_rss_sampler.py` (new) | 5,673 | `3e37509f3f40014a1532b5b71da78c090fcf14490ad4312b0dc0065d0190aaf5` |
| `tests/test_t111120_final_prereg.py` (new) | 7,969 | `c4b6468651a1bb4da7bde4c0274e2d15211e67847dadf281ab075135938a1754` |
| `research/sealed/reserve3/attempt2/reexecution/final/preflight-verification.json` | 11,089 | `28813da316713aadfd0ea88978913f21cff9f63c80100197d41f89d8977b480d` |
| `research/sealed/reserve3/attempt2/reexecution/final/preregistration.json` | 18,331 | `8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666` |
| `research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots` | 945 | `32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8` |
| `research/sealed/reserve3/attempt2/reexecution/final/run-result.json` | 21,267 | `fb04b896ce0542f95e7ad34a344a06d56e23ea2cef0a3b13f72d05697fbae173` |
| `research/experiments/xcii773/prereg-resources.txt` | 1,450 | `6ad70e258d7e1e4ef640a7f1ef7483d8fcfe564ed91f43c0b78b124bb843ff74` |
| `research/experiments/xcii773/pre-run-checks.txt` | 7,725 | `1f6a337c2fd3d03d4913a944b75fc3f965501f05dd301ec27813a3e26506e16d` |
| `research/experiments/xcii773/post-run-checks.txt` | 5,259 | `7d51fbab4ecb3cc904240ca5aee70e96ef92b4f1747147baf6a609e6805a50cc` |
| `research/experiments/xcii773/ots-info.txt` | 2,160 | `da7107a4c84390eabc6bbdf98ca8095f1791b8b9ef5e7b635d674965bb6cb644` |
| `research/experiments/xcii773/reexecution.rc.txt` | 1,047 | `78c6326771410a73dc2a10f11df1eed48740a0dd1c49f132fdb99d30ec8ffe3d` |
| `research/experiments/xcii773/reexecution.stdout.txt` | 795,855 | `b84424e57d75d723e1e8b53833035008cc368fd422231b9ff098fcd6b1cdb772` |
| `research/experiments/xcii773/reexecution.stderr.txt` | 875 | `c653a33a9dd4380741bca640542f332158eb97b57aad221d3f129884ef08a592` |
| `research/experiments/xcii773/rss-samples.jsonl` | 44,183 | `8a0dad94aba818347ca671de6dadf7a31e5aeddc47f33297429d28475f2921df` |
| `research/experiments/xcii773/rss-summary.json` | 667 | `bbe61f91f8e7e14877a20632c09e6ff3487a0300b95d8ebb797b8d09c6b207c9` |
| `research/experiments/xcii773/verdict.transcript` | 791,061 | `8ebecefb170ad52852cc662f747e888abf65a9248c4ffbed599fb4da18747a3f` |
| `research/experiments/xcii773/manifest.txt` | 4,354 | `90e696a887c1d7f43fea94569c774ff83c1cba2d4348facad11e5101be248980` |
| `research/experiments/xcii773/isolation.txt` | 884 | `d16e36ea9f6cf2154093c36e5c57557005541f3d4710de73de9fc7a015ef484e` |
| `research/experiments/xcii773/plugin.build.log` | 537 | `52b53cf8bdddb76c6c697b9ac7de6cfc94f2713a59570c930716874993000561` |
| `research/experiments/xcii773/cold.build.log` | 1,189 | `7d9648825741eb148ba5aa95d9d479328d408dc0896a77af4a38d5f3a5dcda37` |
| `research/experiments/xcii773/tests.txt` | 2,896 | `dc05fc21c778a7327c20e4eda752cb153084d3a2b3526ce7cb74a2abb281ba24` |
| `research/experiments/xcii773/tests_cap_existing.txt` | 3,802 | `4917f0d40cc9b458ee9439b26c66b5c25e75eb594318e1a32802064871fae524` |

This receipt file itself is the only new tracked path not in the table (a file
cannot contain its own digest). Git-ignored working artifacts (not committed):
the workdir `.bench/t111120/reexecution/cold` and the answer copy under it
(`.bench/t111120/reexecution/cold/run/answer.fed`); the pinned answer was never
read or printed.

## 3. Decision 0025 and `cap_rss.sh` authorization

`research/decisions/0025-attempt2-final-memory-cap.md` records the explicit
per-run review authorization above the 16G default, the 3x rule, the hard
ceiling of 28G and the machine-readable line:

```text
authorized-max-gb: 28
```

`tools/cap_rss.sh` changes (backwards-compatible):

- Caps up to 16G still work with no decision; default remains **6G**.
- A cap (or `--as-cap`) above 16G and up to 28G is allowed only with
  `--decision <path>` naming a readable record whose `authorized-max-gb: N`
  line has `N <= 28` and `N >= requested`. Missing/malformed records and
  above-28G caps are refused fail-closed (exit 2) without running anything.
- `--rss-log <path>` verifies the scope cgroup, starts
  `tools/rss_sampler.py` inside the scope before the measured command and stops
  it before reading `memory.peak` / `memory.events`; an unreadable
  `memory.current`, unwritable log path or sampler that fails to become ready
  refuses before the command (exit 3). The command arguments/exit status and
  `memory.max`/`memory.swap.max` verification are unchanged.
- Summary line keeps all prior fields and appends `rss_log`, `rss_samples`,
  `rss_sampler_rc`, `decision`.

## 4. Resource availability and exact cap accounting

Verbatim from `research/experiments/xcii773/prereg-resources.txt`:

```text
=== preregistration resource snapshot (xcii773) ===
utc=2026-12-19T10:54:38Z
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          55           5           1          62          70
Swap:            125           0         125
$ grep -E "MemTotal|MemAvailable|SwapTotal|SwapFree" /proc/meminfo
MemTotal:       131564140 kB
MemAvailable:   73846900 kB
SwapTotal:      131563516 kB
SwapFree:       131560508 kB
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=255490
full avg10=0.00 avg60=0.00 avg300=0.00 total=252199
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   89G  93% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 28G
mem_guard: REFUSE: available=70G < 3 * class_cap=84G (class=custom, cap=28G); stop and report instead of running
mem_guard: available_gb=70 full_avg10=0.00 class=custom class_cap_gb=28 recommended_gb=23 chosen_gb=23 verdict=refuse reason=available_lt_3x_cap_stop_and_report_instead_of_running
rc=3
$ tools/mem_guard.sh --cap 23G
mem_guard: available_gb=70 full_avg10=0.00 class=custom class_cap_gb=23 recommended_gb=23 chosen_gb=23 verdict=allow reason=ok
rc=0
```

Accounting: `MemAvailable = 73,846,900 kB = 75,619,225,600 B`; divided by 3 =
`25,206,408,533 B = 23.47 GiB`, floored to whole GiB = **23G**; `23G x 3 = 69G
<= 70G available`. `28G x 3 = 84G > 70G`, so 28G was not runnable and was not
used. No user application was killed.

## 5. Final preregistration, OTS anchor and preflight

`research/sealed/reserve3/attempt2/reexecution/final/preflight-verification.json`
(11,089 B, sha256
`28813da316713aadfd0ea88978913f21cff9f63c80100197d41f89d8977b480d`)
verified hash/size only: answer `7ea3fd16...` (428,057 B), answer repin,
historical capture driver `bce37433...`, historical adjudicator
`ffe7906c...`, attempt-2 preregistration `f9855d0b...` and `.ots`
`de115b07...`, harness manifest jail `16963caf...`, guard manifest
`dd4ce052...`, freeze attestation `6d1ce5d5...`, image manifest
`6a11b3ea...`, image meta `93357596...`, image allowlist `8109a809...`,
object `ae95ec05...`, query `d3fe55e0...`, prior re-execution prereg and
preflight, decision 0025, tools, proof-exposure 0 lines, `answer_text_read:
false`, `all_pinned_matches: true`, `mismatches: []`. The live
`research/sealed/frozen.json` hash is `cdaae286...` (differs from the
historical pin `38d6a008...` and the XCII.766 live value `b95aec8d...`); it was
not modified and is not read by the kernel re-execution.

The final preregistration (`8fd6ef6c...`, 18,331 B) freezes: 23G cgroup cap
and 23G outer `RLIMIT_AS`, `MemorySwapMax=0`, `OOMPolicy=continue`, outer cap
timeout 3900 s / capture timeout 3600 s, 1.0 s RSS sampling to
`research/experiments/xcii773/rss-samples.jsonl`, answer hash/size, historical
driver/adjudicator/manifest/image/freeze pins, exact command, single-run
outcome policy, and no coverage/admission/reserve change.

OTS stamp output (`rc=0`; proof pending, no confirmed Bitcoin timestamp
claimed):

```text
$ .bench/ots-venv/bin/ots stamp research/sealed/reserve3/attempt2/reexecution/final/preregistration.json
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
STAMP_RC=0
```

`ots info` (`research/experiments/xcii773/ots-info.txt`, `rc=0`) begins:

```text
File sha256 hash: 8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666
```

with pending attestations for the four calendars. The file hash matches the
preregistration SHA-256 and the preregistration bytes were unchanged after stamping.

## 6. Immediate pre-run gate checks

Verbatim key outputs from `research/experiments/xcii773/pre-run-checks.txt`:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          55           5           1          62          70

$ grep -E "MemTotal|MemAvailable|SwapTotal|SwapFree" /proc/meminfo
MemTotal:       131564140 kB
MemAvailable:   73828344 kB
SwapTotal:      131563516 kB
SwapFree:       131560508 kB

$ tools/mem_guard.sh --cap 23G
mem_guard: available_gb=70 full_avg10=0.00 class=custom class_cap_gb=23 recommended_gb=23 chosen_gb=23 verdict=allow reason=ok
mem_guard_23G_rc=0

$ sha256sum (pinned answer; hash/size only, no text read)
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t1111185/emission/answer.txt
7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901  .bench/t111119/emission-repin/answer.txt
428057 .bench/t1111185/emission/answer.txt
428057 .bench/t111119/emission-repin/answer.txt

$ sha256sum (historical driver / adjudicator / manifests / image / meta / allowlist / object / query / tools / prereg / ots)
bce374334440deee50cf19a04f084079ad30e5190c9d4cc06c64a9d6f2a48daa  .bench/reexec-historical-tools/sealed_clean_capture.py
ffe7906cc194338caedba0d8280d4311296a374f1a8911ca8cca9236593ec77f  .bench/t111119/reexecution/adjudicate-ffe7906c
f9855d0b367f7f93d1178197f3e376a31961a14ad8c5d85482ddbb79ddbce42a  research/sealed/reserve3/attempt2/preregistration.json
de115b0798c89725f99f99234e41fa0ee0c1731a6fa08d8c8abd69f1cf2fbfc8  research/sealed/reserve3/attempt2/preregistration.json.ots
16963cafe2363c5e61884b46b81474f2e931937eb599a878c1e911cc9fe0a328  research/sealed/reserve3/attempt2/harness-manifest-jail.json
dd4ce052481dd91a68c0f46c20ff71c0a0857c6b856a30f023cc335f38175b03  research/sealed/reserve3/attempt2/guard-manifest.json
6d1ce5d5eed3a6882d0b3833c2775a5f92a61492fce0df56b379ab6a6d3ac777  research/sealed/reserve3/attempt2/freeze-attestation.json
6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e  .bench/sealed-clean/arm/image/manifest.json
93357596d377e8bd7eadef12fe7a0135aa92b94d456a634d7f554642fc4152d7  research/sealed/sealed-clean/meta.arm.ml
8109a809b0cb18c00da267084f47fdf025ee99242f055e264df91819145de4ab  .bench/sealed-clean/arm/image/allowlist.json
ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da  .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o
d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5  research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt
1ec6e5a69a4d13838cc363352a186ad993758c7c7915399c10ecbfbccd5b13ec  research/decisions/0025-attempt2-final-memory-cap.md
0990e2a39f1f51c77547e429862acb83a52adfd96a03983d5ae8598bd608b98d  tools/cap.sh
222e554b0091c7d60fa31f7dcfea4c706a8807f53dd81daceb78d95d503882b6  tools/cap_rss.sh
b414ea0c37a3eaf8041eb6016827b29094fe1f218d53274ded690e82e5363cc8  tools/rss_sampler.py
8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666  research/sealed/reserve3/attempt2/reexecution/final/preregistration.json
32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8  research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots

$ python3 tools/proof_access.py status (summary)
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 7. Exact final command and verbatim result

Exact preregistered command (working directory `/mnt/1tb_kingston/Tekmerion`):

```text
tools/cap.sh --timeout 3900 23G -- tools/cap_rss.sh --decision research/decisions/0025-attempt2-final-memory-cap.md --rss-log research/experiments/xcii773/rss-samples.jsonl 23G -- python3 .bench/reexec-historical-tools/sealed_clean_capture.py --mode cold --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --answer .bench/t1111185/emission/answer.txt --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json --workdir .bench/t111120/reexecution/cold --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --adjudicator .bench/t111119/reexecution/adjudicate-ffe7906c --cap 23G --timeout 3600
```

`research/experiments/xcii773/reexecution.rc.txt` tail:

```text
rc=5
wall_elapsed_s=317.518
stdout_bytes=795855
stderr_bytes=875
```

Verbatim stderr (`research/experiments/xcii773/reexecution.stderr.txt`):

```text
cap.sh: preflight memory available_gb=70 requested_cap_kb=24117248 required_available_kb=72351744 safety_factor=3 verdict=allow override=0
Rejection: ProcessFailed { code: Some(134) }
sealed_clean_capture: REFUSED: adjudicator rejected (rc=1, kernel rc=134)
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p739678-i739399.scope rss_cap_bytes=24696061952 rss_cap=23G rc=5 memory.max=24696061952 memory.swap.max=0 memory.peak_bytes=24507756544 memory.peak_kb=23933356 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/research/experiments/xcii773/rss-samples.jsonl rss_samples=319 rss_sampler_rc=0 decision=research/decisions/0025-attempt2-final-memory-cap.md
cap.sh: group=739651 rc=5 sampled_group_peak_rss_kb=117488 max_process_vmhwm_kb=30848 elapsed_s=317.514
```

Verbatim inner cold kernel cap summary embedded in the transcript
(`research/experiments/xcii773/verdict.transcript`, 791,061 B, sha256
`8ebecefb...`, 22,192 lines):

```text
cap.sh: group=741063 rc=134 sampled_group_peak_rss_kb=23852224 max_process_vmhwm_kb=23852224 elapsed_s=308.173
```

The only kernel error line is `Fatal error: allocation failure during minor GC`
(1 occurrence in stdout and transcript). **Verdict/residual line: none.** The
transcript and stdout contain zero occurrences of `CheckedVerdict`,
`===VERDICT===`, `===CLOSED===`, `===RESIDUAL===`, `===END===`, `VERDICT` and
`RESIDUAL`; `conclusion_sha256` is null; the adjudicator rejected with
`ProcessFailed { code: Some(134) }`. The capture wrote `manifest.txt`
(4,354 B) with `cold_exit_code=134`, `cold_wall_s=308.175451`, and matching
answer/object/query/manifest/image/helper digests. The compiled plugin digest is
`1895f7bafa89fe239507b92bbd3a3e837faf09ebb5e153205061b912d51db34e` (1,892,256 B),
differing from the historical attempt-2 plugin pin `19104fb9...` exactly as in
the XCII.766 run because the new workdir/setup.stub absolute path is embedded;
the plugin source was never printed or read. The cold binary matched the
expected digest `57b5711e...`.

## 8. Memory measurement and RSS curve

- Cgroup: `/user.slice/user-1000.slice/user@1000.service/app.slice/run-p739678-i739399.scope`
  with `memory.max=24,696,061,952` B (23G), `memory.swap.max=0`,
  `memory.peak_bytes=24,507,756,544` B (`23,933,356` kB; `22.8246` GiB;
  `99.2375%` of the cap and `188,305,408` B below it).
- `memory.events`: `max=0`, `oom=0`, `oom_kill=0`, `oom_group_kill=0`. The
  cgroup cap did **not** fire and there was no cgroup OOM kill.
- Kernel process `VmHWM=23,852,224` kB (`24,424,677,376` B), deep inside the
  23G address-space limit; the abort message matches address-space exhaustion
  (`RLIMIT_AS` 23G from outer `cap.sh`, capture `--cap 23G`, and inner cold
  `cap.sh`), not a cgroup OOM. This inference is stated explicitly as an
  inference: no `VmPeak` snapshot was captured at abort.
- `tools/rss_sampler.py summarize` output
  (`research/experiments/xcii773/rss-summary.json`):

```json
{
  "delta_first_last_bytes": 27381760,
  "first_bytes": 11124736,
  "first_elapsed_s": 0.0,
  "first_epoch_s": 1797677727.684,
  "last_bytes": 38506496,
  "last_elapsed_s": 317.451,
  "last_epoch_s": 1797678045.135,
  "max_bytes": 24506605568,
  "max_peak_bytes": 24507756544,
  "min_bytes": 11124736,
  "n_samples": 319,
  "overall_slope_bytes_per_s": 79710585.18,
  "overall_slope_mib_per_s": 76.017938,
  "span_s": 317.451,
  "tail_slope_bytes_per_s": -23687645.553,
  "tail_slope_mib_per_s": -22.590299,
  "tail_window_s": 79.363
}
```

- Curve landmarks (from `rss-samples.jsonl`): start 11,124,736 B at t=0;
  6 GiB at 64 s; 12 GiB at 75 s; 16 GiB at 82 s; 20 GiB at 89 s; 22 GiB at
  101 s; max current 24,506,605,568 B at 277 s; plateau 102–316 s (215 samples)
  with slope **3,034 B/s = 0.0029 MiB/s (levelling)**; final post-exit sample
  38,506,496 B at 317.451 s. The overall positive slope (76 MiB/s) is the
  initial ramp; the negative tail slope (−22.6 MiB/s) is the final sample after
  the child exited, not a decline during the run.
- True peak beside the 0.39 GB private witness: `24,507,756,544` B
  (`22.8246 GiB`) versus the private ARM p384 witness `397,033,472` B
  (`387,728` kB; source
  `research/decisions/0024-rss-cgroup-cap-for-attempt2-reexecution.md` /
  `research/receipts/xcii765-attempt2-reexecution-preparation.md`), ratio
  **61.727x**. The prior 6G run's cgroup peak was `6,442,450,944` B (16.23x
  the witness). This run did not close; the comparison is reported for honest
  memory accounting only.

## 9. Outcome and bookkeeping

- Status: **`no verdict: resource limit`**.
- `outcome_class: failed`; `resource_limit_hit: true`; `cgroup_capped: false`;
  `not_refused: true`; `not_a_failure_of_the_target: true`;
  `target_remains_spent: true`; `new_attempt_claimed: false`.
- Kernel rc=134, adjudicator rc=1, capture rc=5, no verdict line, no
  `conclusion_sha256`, no manifest verdict.
- The only permitted final run was executed once; no retry, no second cap, no
  second target, no constructor/verifier/answer change. The target was already
  spent and remains spent; no coverage, admission or refusal was inflated.
- Per the allowed write paths and no-ledger-change rule, no
  coverage/evidence/reserve ledger was modified; the outcome is recorded in
  `research/sealed/reserve3/attempt2/reexecution/final/run-result.json`
  (21,267 B, sha256 `fb04b896...`). If the orchestrator maintains a separate
  spend/attempt ledger entry, it must record `no verdict: resource limit` with
  this run-result as the receipt (not a refusal and not a failure of the
  target).

## 10. Proof exposure and blob sizes

`python3 tools/proof_access.py status` after the run: `content_read=false`,
`locked=true`, exposure log 0 lines
(`wc -l research/axis-a/proof-consultations.jsonl` = `0`). No proof file was
read, listed, copied or hashed; no answer text was read or printed (hash/size
only). All new/changed files are below the 8,388,608-byte blob limit; the
largest evidence file is `research/experiments/xcii773/reexecution.stdout.txt`
at 795,855 B, followed by `verdict.transcript` at 791,061 B.

## 11. Focused checks

Verbatim tail of `python3 -m unittest tests.test_cap_rss tests.test_rss_sampler tests.test_t111120_final_prereg -v`
(`research/experiments/xcii773/tests.txt`):

```text
test_allocation_over_cap_is_oom_killed ... ok
test_arguments_and_exit_status_passthrough ... ok
test_at_most_one_heavy_session ... ok
test_decision_authorizes_17g_up_to_28g ... ok
test_decision_validation_fail_closed ... ok
test_default_cap_is_6g ... ok
test_invalid_limit_or_missing_command_refused ... ok
test_refuses_above_16g_without_decision_and_above_28g_always ... ok
test_refuses_limit_above_16g ... ok
test_rss_log_samples_once_per_second_and_reports_peak ... ok
test_rss_log_unwritable_refuses_before_command ... ok
test_small_allocation_succeeds_under_128m ... ok
test_unavailable_enforcement_refuses_without_running ... ok
test_missing_cgroup_refused_without_output ... ok
test_samples_cgroup_and_summarizes_curve ... ok
test_summarize_rejects_empty_or_malformed ... ok
test_decision_authorization_and_hash ... ok
test_preregistration_anchored_to_ots_and_preflight ... ok
test_preregistration_frozen_fields ... ok
test_referenced_evidence_paths_exist_and_answer_not_copied ... ok
test_run_result_honest_no_verdict_and_no_retry ... ok

----------------------------------------------------------------------
Ran 21 tests in 5.758s

OK
```

Existing cap tests (`research/experiments/xcii773/tests_cap_existing.txt`):
`bash tests/cap_defaults.sh` — 39 passed, 0 failed, `ALL PASS`;
`bash tests/cap_preflight.sh` — 9 passed, 0 failed, `ALL PASS`;
`sh tests/mem_guard.sh` — 9 passed, 0 failed, `ALL PASS`;
`bash tests/cap_heavy_lock.sh` — 7 passed, 0 failed, `ALL PASS`.
`bash -n tools/cap_rss.sh` and `python3 -m py_compile tools/rss_sampler.py` both
returned rc=0.

## 12. Honest limits

- **28G was not run** because `MemAvailable` was 70.43 GiB (< 84 GiB 3x rule);
  the frozen 23G cap is the guard-recommended host-safe maximum at that
  snapshot.
- The cgroup v2 RSS cap did **not** fire (`memory.events.max=0`, `oom_kill=0`,
  peak 22.8246 GiB < 23G). The kernel aborted with the same OCaml
  allocation-failure message as attempt 2 under the 23G `RLIMIT_AS` imposed by
  `cap.sh` (`--cap 23G`); the 23G address-space ceiling is the inferred binding
  limit (no `VmPeak` was sampled at abort).
- No verdict or conclusion was reached; no mathematical failure of the target
  is claimed. The target remains spent and no new attempt was claimed.
- Only one final run was performed; the preregistration did not permit a retry
  or a second cap, so none was attempted even though the cgroup cap did not
  fire.
- The 1-second sampler ran inside the scope; its own RSS (~tens of MB) is
  included in the cgroup `memory.peak`/RSS curve, so the kernel's exact own
  peak is the `VmHWM=23,852,224 kB` figure (the cgroup peak is ~84 MB higher).
- Live `research/sealed/frozen.json` (`cdaae286...`) differs from the
  historical attempt-2 pin (`38d6a008...`); it was not modified and is not read
  by the kernel re-execution. Live engine binaries differ from the historical
  pins; the historical capture driver (`bce37433...`) and historical
  adjudicator copy (`ffe7906c...`) were the executed bytes.
- The plugin digest differs from the historical plugin pin for the same
  workdir-path reason as XCII.766; the plugin source was never read or printed.
