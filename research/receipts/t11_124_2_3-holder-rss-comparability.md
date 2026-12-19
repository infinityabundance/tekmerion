# T11.124.2 / T11.124.3 — failed-proof heap holder, RSS sampler conflict, and witness comparability

- **Tasks:** T11.124.2 (failed-proof live-heap holder) and T11.124.3 (RSS sampler
  conflict and witness comparability).
- **Branch:** `staging` at base `85ec012b65c92f675b657ac08886ef305d6a5e85` (no
  commit/push by this subagent; orchestrator verifies and publishes).
- **No answer text or human proof was read or printed.** The pinned answer was
  checked by hash/size only (`7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`,
  428,057 bytes, unchanged). `research/axis-a/proof-consultations.jsonl`
  remains 0 lines (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`).
- **Evidence directory:** `research/receipts/t11_124_3-measurements/`
  (all blobs < 8 MiB; largest is `dev_real_p384_trace.json` at 7,709,380 B).
  `free -g` was recorded before each heavy run; available memory was 74 GiB.
  All heavy runs were one at a time under `tools/cap_rss.sh` / `tools/cap.sh`.

## Files changed

| File | Change |
|---|---|
| `tools/bridge_fwd_mont.ml` | Failed-proof reclaim helper (`fwd_reclaim_after_failure`), bounded failure message (`fwd_truncate_failure_message`), used on failure paths of `fwd_guarded_int_arith` and `fwd_prove_imps`. |
| `tools/cap.sh` | Group RSS sampler now sums the command process subtree (group leader, PGID members and parent-chain descendants, including nested `setsid` sessions). |
| `tools/cap_rss.sh` | RSS sampler runs in the outer wrapper outside the measured cgroup; inner/outer ready/stop/done handshake; inner writes authoritative cgroup stats before exit; outer prints summary. |
| `tools/rss_sampler.py` | `--done-file` handshake; strict finite/non-negative/integer validation in `summarize`. |
| `tools/memory_ledger.py` | Instrumentation signature normalized options defaults + `probe_source_sha256` + `patch_profile`; gate reports both signatures. |
| `tools/tomont_memory_diagnosis.py` | Legacy pre-T11.123.9 patch anchors (`LEGACY_ANCHORS`) so old disposable phase answers can be re-run with current probe/marker instrumentation without changing the old proof path. |
| `tests/bridge_fwd_cert_selftest_driver.ml` | 5 new checks for message bounding and transient-heap reclaim (74 checks total). |
| `tests/test_bridge_fwd_cert.py` | Structural checks for the reclaim/truncation helpers. |
| `tests/test_cap_rss.py` | 2 new tests: nested `cap.sh` tree sampling; sampler survives workload OOM and records final sample. |
| `tests/test_rss_sampler.py` | Large 23 GiB / 8-hour summary test; malformed/unwritable refusal tests; done-file test. |
| `tests/test_memory_ledger.py` | Tests for normalized missing option, probe-source/patch-profile mismatch, and legacy anchor profile preservation. |
| `research/axis-a/mathematical-memory-ledger.json` / `.md` | Regenerated from the same five stored Stage-0 measurements with the new signature fields (7,932,655 B JSON, validated/adjudicated). |

## T11.124.2 — holder diagnosis and fix

### Reproduced mechanism (actual output in `failed_proof_heap_probe.out`)

A synthetic HOL Light closure with 5 integer variables and 30 assumptions was
passed to `prove(tm, INT_ARITH_TAC)` and failed. Only lengths/counts and GC
statistics were printed; no term or answer text was printed.

```text
START quick_gb=0.039 heap_gb=0.074
CASE first_no_gc outcome=Failure wall=10.934 fail_len=1735 quick_gb=1.354 heap_gb=1.367
CASE second_no_gc outcome=Failure wall=10.631 fail_len=1735 quick_gb=1.845 heap_gb=1.858
AFTER_FULL quick_gb=0.039
CASE third_after_gc outcome=Failure wall=10.774 fail_len=1735 quick_gb=1.355 heap_gb=1.368
END_FULL quick_gb=0.039
```

- The `Failure` message was **1,735 bytes**, so the exception value is not
  the holder.
- Immediately after failure `Gc.quick_stat` counted 1.354 GiB "live", but
  `Gc.stat()` (full major GC) reclaimed it to 0.039 GiB. The heap was
  unreachable floating garbage from the failed search, not a reference chain.
- A second failure without a full GC saw 1.845 GiB (GC partially reclaimed),
  while forcing a full GC before the next attempt kept the peak at the single
  failure's 1.355 GiB and returned to 0.039 GiB afterwards.
- The old 23G trace markers are consistent with this: at seq 307
  `gc_live_bytes=447,773,704`, `gc_free_words=1,920,194`,
  `gc_major_collections=92`; at seq 308 (after the failed first `try_val`)
  `gc_live_bytes=21,548,603,688`, `gc_free_words=125,272`,
  `gc_major_collections=103`, `gc_fragments=34,383,973`,
  `gc_top_heap_words=2,730,081,787`. The trace ran with `--full-gc off`, so
  `gc_live_bytes` was `Gc.quick_stat` and included uncollected transient state.
  Between those markers only the failed `prove` ran; no bridge memo table,
  `try_val` argument growth, or probe root was involved (the probe retains no
  term roots and has no global marker table).

**Classification:** not exception value, not bridge memo table, not `try_val`
retaining its argument, not probe instrumentation. It is the failed general
`INT_ARITH_TAC`/`REAL_LINEAR_PROVER` transient search state becoming
unreachable at exception unwinding, with the major GC scheduling cycle still
accounting the old heap; the pinned HOL Light kernel also formats `string_of_term`
in some failure messages, so project code now bounds failure text too.

### Fix

`tools/bridge_fwd_mont.ml` (inside `FWD_CERT_STANDALONE`):

- `fwd_failure_message_limit = 512` and `fwd_truncate_failure_message`.
- `fwd_reclaim_growth_bytes = 32 * 1024 * 1024` and
  `fwd_reclaim_after_failure ?threshold_bytes before_live_words`: if a failed
  attempt grew `Gc.quick_stat().live_words` by at least the threshold, runs
  `Gc.full_major ()` and increments `fwd_reclaim_count`. Success paths do no
  GC work beyond the quick counter read.
- `fwd_guarded_int_arith` wraps its `prove(... INT_ARITH_TAC)` failure path;
  `fwd_prove_imps` wraps the >8-assumption bounded certificate failure path.

The old 46-assumption general `INT_ARITH` path was already replaced by the
bounded certificate (T11.123.9/T11.124.1); this fix prevents any remaining
caught failed attempt (and future guarded call sites) from leaving uncollected
gigabytes or unbounded failure strings. Remaining direct `INT_ARITH_TAC` call
sites in `tools/bridge.ml` are still a follow-up (T11.124.5).

### Tests (verbatim)

`tests/bridge_fwd_cert_selftest.sh` under `tools/cap.sh --timeout 300 4G`:

```text
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=74 failures=0)
```

The 5 new checks cover short-message preservation, long-message truncation
with prefix/count, reclaim trigger on >32 MiB transient growth, full major GC
removing the transient garbage, and no GC below threshold.

Fast Python suites (`tests.test_rss_sampler`, `tests.test_memory_ledger`,
`tests.test_bridge_fwd_cert`):

```text
Ran 27 tests in 2.022s

OK
```

## T11.124.3 — RSS sampler conflict and witness comparability

### Sampler diagnosis

- The `rss_sampler.py` 1-second cgroup log was not the conflicting number: for
  the old 23G trace it recorded up to 24,319,205,376 B with cgroup
  `memory.peak_bytes=24,696,061,952`.
- The conflicting `sampled_group_peak_rss_kb=71360` came from `tools/cap.sh`,
  whose sampler summed only processes with `pgid == group`. The workload ran
  through a nested `tools/cap.sh` which uses `setsid`, so its process group
  moved and the outer sampler saw only wrapper processes. The 4G trace receipt
  already showed both lines (outer 71,656 kB; nested 4,157,092 kB).
- `rss_sampler_rc=137` in the 23G trace occurred because the sampler itself
  ran inside the capped cgroup and was OOM-killed.

### Sampler fixes

- `tools/cap.sh`: sampler now walks the command process subtree by
  `pid/ppid/pgid/rss`, including descendants that started a new session.
  Verified on real runs: old-matched witness outer `cap.sh` line now reports
  `sampled_group_peak_rss_kb=405544` against cgroup
  `memory.peak_bytes=404275200` (previously ~71 MB); current witness reports
  `428188` against `458412032`; target trace reports `569976` against
  `548483072` (includes outer wrapper/sampler overhead).
- `tools/cap_rss.sh` + `tools/rss_sampler.py`: the sampler is launched by the
  outer wrapper, outside the measured cgroup, against the verified cgroup dir.
  Inner scope writes the cgroup path, waits for sampler ready before running
  the command, then on command completion writes stop, waits for the sampler's
  `--done-file`, and only then reads `memory.peak`/`memory.events`. The outer
  wrapper stops/waits the sampler, counts samples, merges stats written by the
  inner scope, and prints the existing `cap_rss.sh:` line. A sampler start
  failure refuses before the command runs.
- `summarize` now fails closed on non-finite/negative elapsed/epoch, negative
  or non-integer `memory_current_bytes`, and malformed `memory_peak_bytes`.

### Sampler tests (verbatim)

`python3 -m unittest tests.test_cap_rss -v` (`cap_rss_tests_verbatim.txt`):

```text
Ran 22 tests in 7.181s

OK
```

Includes new `test_outer_group_sampler_sees_nested_cap_session` and
`test_rss_log_survives_workload_oom_and_records_final_sample`, plus existing
refusal/oom/lock/policy tests.

`tests.test_rss_sampler` (part of the 27-test run above) adds a 23 GiB /
8-hour-span summary check, malformed cgroup/output refusal checks, and the
done-file handshake check.

### Witness comparability

`tools/memory_ledger.py` now defines the instrumentation signature as:
normalized option defaults (`full_gc`, `objects`, `trace`, `skip_decoded`,
`step_stride`, `memprof`, `memprof_sites`, `force_gc`, `policy`, `cap`),
`probe_source_sha256`, and `patch_profile` (sorted `what`/`count` pairs from
`meta.patched_answer.patch.replacements`). Missing `skip_decoded` is treated
as `False`; a different probe source or patch profile is `not_comparable`.
The gate output records both complete signatures under `instrumentation`.

The old disposable baseline phase answer
(`.bench/t11_123_1/dev_run/phase.answer`, SHA-256 `860fbac5...`, never printed)
was re-run with the current probe and current marker patcher (legacy anchors
preserve its old `prove(... INT_ARITH_TAC)` path; profile matches the current
29-entry marker profile exactly). The current-code witness was re-run with the
same options and probe.

`memory_ledger.py gate` on this **matched** pair
(`gate_dev_matched.json`):

```text
memory_ledger: gate=fail comparable=True matched_workload=True matched_instrumentation=True sha256=7e612e0cf48809172419016bdf624a0495cc548b8eb1c110b8cad915d494a22b
memory_ledger: adjudicate=ok gate_overall=fail matched=True inspector=True
```

| Metric | Old code, matched instrumentation | Current code | Ratio | Gate |
|---|---:|---:|---:|---|
| `peak_live_bytes` | 105,262,376 | 105,265,376 | 1.000029 | pass |
| `peak_rss_kb` | 237,560 | 237,588 | 1.000118 | pass |
| `allocated_in_run_bytes` | 23,175,948,472 | 23,176,142,560 | 1.000008 | pass |
| `peak_cgroup_bytes` | 404,275,200 | 458,412,032 | 1.133911 | **fail** |
| `peak_sharing_ratio` | 3.816796 | 3.816796 | 1.000000 | pass |

The regression gate now fires: the private p384 witness has a real matched
cgroup peak increase of 1.1339 (> 1.10). Both runs returned `checked=True`
with the same verdict conclusion hash (`0a8ded2b...d9af210`). The other four
metrics pass; no cause is claimed beyond the emitted answer/code change.

### Private witness vs development target at the same marker

All on the current bounded code with the same probe (`606d4223...`) and marker
set; witness run uses `--full-gc off --trace --skip-decoded --objects 0
--top-relations 1 --cap 2G`; target uses the same probe flags under decision
0028 (`--full-gc off --trace --skip-decoded --objects 0 --top-relations 1 --
cap 23G --policy reserve --reserve 8G`).

Shared marker `bridge:prove_bound:1:3:entry` (assumption count in the label is
`3` for both; both sides finish checked/refused without a failing proof):

| Run | seq | wall_s | `gc_live_bytes` | `rss_kb` | `cg_current_bytes` |
|---|---:|---:|---:|---:|---:|
| private witness trace | 241 | 15.222862 | 256,213,536 | 304,040 | 333,877,248 |
| development target trace | 218 | 19.310002 | 426,252,520 | 510,768 | 545,861,632 |

At `bridge:solve_residual:1`:
- private witness: 3 occurrences, residual quotient `bad` empty, **0**
  `solve_residual:force_atom` markers and **0** `force_atom:prove` markers
  (first seq 639: live 277,483,280 B, RSS 334,848 kB, cgroup 366,272,512 B).
- development target: 1 occurrence (seq 302: live 432,423,784 B, RSS
  510,804 kB, cgroup 546,332,672 B), then `bad_nonempty:75`, 75
  `solve_residual:force_atom:entry:127` markers, `progressed:0:127`, and **0**
  `force_atom:prove` markers. `fwd_zero` was not attempted first in either
  current run: the bounded path decides outside the kernel and refuses the
  75 binary-undecided atoms before any branch proof (`FWD_UNCERTIFIABLE_ATOM:
  75 of 75 ...`). The historical old run did attempt `fwd_zero` first and its
  failed prove left the +21.1 GB transient heap described above.

Peak memory for the witness trace: cgroup peak 464,035,840 B, max marker
`gc_live_bytes` 320,490,248 B, RSS summary max 461,955,072 B. Development
target trace: cgroup peak 548,483,072 B, max marker `gc_live_bytes`
442,167,792 B, RSS summary max 547,540,992 B. The current target/witness
cgroup ratio is 1.182×; the historical 23 GiB / ~397 MB ≈ 62× comparison is
from the old unbounded `INT_ARITH_TAC` path, not the current bounded path.

## Remaining blockers / honest notes

1. **Real cgroup peak regression remains open:** matched witness cgroup peak
   404,275,200 -> 458,412,032 B (1.1339). The gate now reports `fail`; no
   threshold or measurement was adjusted to hide it.
2. **Failed general `INT_ARITH_TAC` still exists in pinned HOL Light:** project
   code reclaims and bounds messages on failure paths; direct `INT_ARITH_TAC`
   sites in `tools/bridge.ml` still need the T11.124.5 guard/certificate
   migration.
3. **Target still ends at refusal, not a kernel verdict:** 75 residual quotient
   atoms remain undecidable to singleton 0/1 (T11.124.4 scope).
4. **Sampler granularity:** 1 s sampling can miss a sub-second spike between
   samples; `memory.peak` is the cgroup high-water mark and is reported. If
   the inner scope shell itself is OOM-killed before writing stats, the outer
   wrapper reports a missing-stats error rather than fabricating peaks.

## Suggested TODO update (not edited here)

- T11.124.2: completed — root cause measured as unreachable failed-`INT_ARITH`
  transient heap (not exception/memo/try_val/probe), reclaim + bounded failure
  message added, 74-check selftest and probe evidence recorded.
- T11.124.3: completed for acceptance (sampler/tree fixes and tests; matched
  baseline/gate fires; same-marker witness/target comparison recorded), with
  the real 1.1339× cgroup peak regression explicitly recorded and left for a
  follow-up fix/decision.
