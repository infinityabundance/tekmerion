# XCII.739 — T11.116.15 full lifecycle instrumentation and automatic performance receipts

T11.116.15 (P0).  This receipt records a reusable lifecycle instrumentation
probe and receipt generator that records all ten requested lifecycle stages
with stage-level wall/CPU/peak-memory/allocation data and relevant metrics
(exact matrix density, elimination fill-in, exact coefficient bit lengths,
certificate/evidence sizes), reusing the committed XCII.721 sealed-check profile
for the HOL/kernel path and running a small real standalone-tool probe on
committed sparse-linear and incremental-DSFB (residual-directed discovery) fixtures.  No unmeasured value is
invented: absent or inapplicable data is labelled `N/A` or `unmeasured` with a
reason, and profiler availability is honestly probed (`perf`, flamegraph,
DHAT, heaptrack, Criterion, tracing absent; valgrind Cachegrind fails on the
host loader).  No file under `src/`, no frozen emitter/manifest/pin, no
coverage row and no reserve population changed or was used.  No human proof
path was read or listed (`research/axis-a/proof-consultations.jsonl` is 0
lines).  No sealed mode was weakened and no coverage, reserve, admission,
soundness, trusted-base, HOL/kernel-speedup or external-code performance claim
is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `3e38e02e`
- supersedes: []
- superseded_by: null
- Task: T11.116.15 (P0), under decision 0010 (`16G` heavy cap; probe compile
  ran under `4G` and probe runs under `2G` one heavy process at a time)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.15,
  `tools/profile_sealed_check.py`, XCII.721 profile,
  `research/axis-a/performance-ambitions.json`, `tools/marginal_cost.py`

Repository state line generated with `tools/receipt_state.sh` at the
implementation commit before this receipt was added:

```text
base=3e38e02ec247c5540d98fb9ee12c0f806da38277 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added `tools/lifecycle_perf_probe.rs` (standalone Rust probe; includes
`tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs` and
`tools/native_arith_check.rs` read-only via `#[path]`), `tools/lifecycle_perf_receipt.py`
(capture + deterministic build/check/validate), the receipt schema
`research/axis-a/lifecycle-perf-receipt.schema.json`, the raw measured capture
`research/receipts/xcii739-lifecycle-perf-capture.json`, the generated
automated receipt `research/axis-a/lifecycle-perf-receipt.{json,md}` and 17
focused tests in `tests/test_lifecycle_perf_receipt.py`.  The receipt contains
three runs: the reused XCII.721 committed profile (wall-only partial stages,
with explicit per-stage unmeasured CPU/RSS/allocation reasons) and two real
measured probe runs on the committed `fold4.system` and
`fold4_missing_terminal.{system,candidates}` fixtures.  Every run contains all
ten lifecycle stages in canonical order with `measured`, `partial`,
`not_applicable` or `unmeasured` status.

## 2. Files added/changed

Implementation files (sha256/bytes measured on the committed tree; generated
outputs are refreshed in the following marginal-cost refresh commit):

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/lifecycle_perf_probe.rs` | standalone lifecycle probe (read-only tool includes) | 50746 | `cbe56e91eaa95000563a8f984b94acb5f0dcfe2aefc966f92b962c739a71fbe5` |
| `tools/lifecycle_perf_receipt.py` | capture/build/check/validate receipt generator | 87562 | `6dd095a32155d55ee2d4c634d299e1f8024a15a630a93fda5f319443ff095ef7` |
| `tests/test_lifecycle_perf_receipt.py` | schema/determinism/refusal tests (17) | 22259 | `f533f09ab5e4c2d1a4ff07df56dc0cf9189e54daaa64d4862e5c9328be2f4327` |
| `research/axis-a/lifecycle-perf-receipt.schema.json` | JSON schema for receipt | 10018 | `000eeb1eb6985d12c0fb6583c1c776c0c8599aa5d4b28d08b9810a53509c4716` |
| `research/receipts/xcii739-lifecycle-perf-capture.json` | raw measured capture (probe + cap summaries + availability) | 45791 | `980a159039482318f1cb013266fde97318e6f396257518f6d41652a89cb4cf30` |
| `research/axis-a/lifecycle-perf-receipt.json` | generated automated performance receipt | generated | regenerated on refresh |
| `research/axis-a/lifecycle-perf-receipt.md` | human-readable generated receipt | generated | regenerated on refresh |
| `TODO.md` | T11.116.15 marked done | — | modified in this commit |

## 3. Lifecycle stage coverage

Canonical stage vocabulary (all ten per run): `environment_init`,
`input_validation`, `decode`, `semantics_normalise`,
`relationships_construct_canonicalise`, `certificate_eliminate_reconstruct`,
`obstruction_discovery_search`, `proof_emit`, `kernel_init_adjudicate`,
`evidence_serialise_replay`.

Measured probe stage walls (seconds; full CPU/peak-RSS/allocation values are in
the automated receipt; `N/A` is explicit not-applicable):

| stage | sparse `fold4` | incremental `fold4_missing_terminal` | XCII.721 reuse |
|---|---:|---:|---:|
| `environment_init` | 0.000001192 | 0.000003676 | 639.579773903 |
| `input_validation` | 0.000039534 | 0.000039865 | 0.127336740 |
| `decode` | 0.000159788 | 0.000141995 | 1.675103000 |
| `semantics_normalise` | 0.000285543 | 0.000016310 | 1.708843231 |
| `relationships_construct_canonicalise` | 0.000023824 | 0.000278851 | N/A |
| `certificate_eliminate_reconstruct` | 0.000212246 | N/A (inside discovery) | N/A |
| `obstruction_discovery_search` | N/A | 0.000701298 | N/A |
| `proof_emit` | 0.000049372 | 0.000058690 | 14.779810190 |
| `kernel_init_adjudicate` | 0.000264022 | 0.000408662 | 0.016173840 |
| `evidence_serialise_replay` | 0.000250738 | 0.000101499 | 0.043410301 |

The two measured probe runs also record per-stage `cpu_user_s`, `cpu_sys_s`,
`peak_rss_kb` (process VmHWM at stage end), `rss_kb`, counting-allocator
`allocations`/`alloc_bytes`/`deallocations`, and per-run totals:

- sparse run: wall `0.001384442` s, cpu_user `0.002377` s, peak RSS `3520` KiB,
  `40565` allocations / `1687115` bytes, `1902` reallocations.
- incremental run: wall `0.001835956` s, cpu_user `0.002788` s, peak RSS
  `3368` KiB, `49685` allocations / `1664636` bytes, `1963` reallocations.

The XCII.721 reused run is `partial`: wall spans are derived from committed
buckets (sums rounded to 9 decimals; non-additive across process boundaries),
and every per-stage CPU/RSS/allocation field is null with an explicit unmeasured
entry.

## 4. Measured metrics (actual values, no invented numbers)

Sparse `fold4.system` (`tools/sparse_linear_cert.rs`):

- input bytes `1985`, sha256 `86df236d691b6d436aefd79af66742a185abedfe6a96a0ecf13babd0cc1636e3`;
  `11` facts, `26` atoms; input coefficient max bit length `513`.
- canonical matrix `26` rows x `11` cols, `nnz=43`, density
  `43/(26*11)=0.15034965034965034`.
- solver `auto:markowitz`, blocks `1`, eliminations `0`, fill-ins `0`,
  fill-in per initial nnz `0`, pivots `11`, primes `0`, reconstruction attempts
  `0`, exact verification passes `1`.
- certificate: scale bit length `1`, nonzero coefficients `11`, coefficient
  bit lengths max `449` / min `1`, payload `2764` B, full certificate
  `2843` B, sha256 `fa884e4c51401a9ae3def62a97c999e9f24a0aa43b3d3b51d5072fb029d8dc29`,
  digest `7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9`,
  residual rows `26`, independent verification `true`, replay `true`.

Incremental `fold4_missing_terminal` (`tools/incremental_dsfb.rs` +
`tools/native_arith_check.rs`):

- system `1923` B (`366056b2...`), candidates `286` B (`4a98a770...`); decoded
  `10` base facts and `4` candidates; universe `26` atoms / `26` cols.
- candidates accepted `1`, rejected irrelevant `3`, discovery steps `1`, final
  rank `11`, nullspace dim `15`, witness checks `1`, `ops_total_terms=220`
  (row reductions `11`, row reduce terms `36`, basis updates `3`, nullspace
  updates `47`, exact verifications `1`, full recomputes `0`).
- certificate: same `2843` B / payload `2764` B / digest `7040e9ac...`, max
  coefficient bit length `449`, min `1`, scale bits `1`; independent
  `native_arith_check` verification `true` with digest match `true`; evidence
  JSON `2562` B sha256 `0f8549df177d48335ac94b6718d75a619da2db59de3ee51f56a0cc4a44d2c76a`.

XCII.721 reused profile metrics: kernel peak RSS `360164` KiB, kernel cap
elapsed `654.413` s, compile peak RSS `65472` KiB, outer cap elapsed `656.391`
s / max VmHWM `41848` KiB / sampled group peak `71876` KiB, GC minor word
delta `2896929521`, major word delta `59541377`, `173` GC probes, CPU line sum
`2.847260999999715` s, simulation CPU sum `2.81197099999972` s.

## 5. Honest tool availability and cache-miss status

The capture probed each required tool and recorded absence/failure verbatim:

| tool | available | detail |
|---|---|---|
| `perf` | no | absent: perf binary not found on PATH |
| `flamegraph` | no | absent: flamegraph.pl not found |
| `dhat` | no | absent: no dhat binary on PATH and no dhat dependency |
| `heaptrack` | no | absent: heaptrack binary not found on PATH |
| `valgrind_cachegrind` | no | valgrind-3.24.0: probe failed rc=132 (`Unrecognised instruction at address 0x4029f0d`) |
| `criterion` | no | absent: no criterion binary/dependency |
| `tracing` | no | absent: no tracing binary/dependency; probe uses Instant/getrusage/`/proc` |
| `rustc` | yes | `rustc 1.98.0 (88d9e12ae 2026-08-18)` |
| `cap_sh` | yes | `tools/cap.sh` present |

`cache_misses` is therefore an explicit `unmeasured` metric in both probe runs
and the reused XCII.721 run (value null, reason recorded); no cache-miss value
or claim is made.  No flamegraph/DHAT/heaptrack/Criterion/tracing artefact is
claimed.

## 6. Actual commands, cap summaries and resource preflight

Preflight (`free -g` / `df -h` recorded in the capture; one heavy process at a
time; compile cap 4G requires 12G available, observed 39G available):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          85           2           0          35          39
Swap:           125           4         121
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  101G  93% /mnt/1tb_kingston
```

Capture commands (verbatim; from the committed capture):

```text
$ tools/cap.sh --timeout 300 4G -- rustc --edition 2021 -O tools/lifecycle_perf_probe.rs -o .bench/t11111615/capture/lifecycle_perf_probe
cap.sh: group=1685170 rc=0 sampled_group_peak_rss_kb=441252 max_process_vmhwm_kb=447092 elapsed_s=1.994
$ tools/cap.sh --timeout 120 2G -- .bench/t11111615/capture/lifecycle_perf_probe sparse research/fixtures/sparse-linear/fold4.system --cert-out .bench/t11111615/capture/fold4.cert
cap.sh: group=1685318 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
$ tools/cap.sh --timeout 120 2G -- .bench/t11111615/capture/lifecycle_perf_probe incremental research/fixtures/incremental-dsfb/fold4_missing_terminal.system research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates --cert-out .bench/t11111615/capture/fold4_missing_terminal.cert --evidence-out .bench/t11111615/capture/fold4_missing_terminal.evidence.json
cap.sh: group=1685357 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.026
```

The two sub-500 ms probe cap summaries sample `0` for peak RSS (honest
limitation of the 0.5 s group sampler); the probe's own process VmHWM
(`3520` KiB sparse, `3368` KiB incremental) is recorded as the measured run
peak.  The session ledger counts the build, two probe runs and the failed
Cachegrind availability probe (4 sessions, `nonzero_rc=1` from the expected
cachegrind failure only):

```text
$ python3 tools/session_budget.py --ledger .bench/t11111615/sessions.jsonl
kernel_sessions=4 elapsed_s=2.102 max_session_s=1.994 nonzero_rc=1
```

## 7. Verification performed

```text
$ python3 -m unittest tests.test_lifecycle_perf_receipt -v
...
Ran 17 tests in 0.175s
OK
$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
$ python3 tools/lifecycle_perf_receipt.py --validate research/axis-a/lifecycle-perf-receipt.json
lifecycle_perf_receipt: validate=ok path=research/axis-a/lifecycle-perf-receipt.json runs=3 stages=10
$ python3 tools/receipt_lint.py --list
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The tests cover schema consistency with the JSON schema file, byte-for-byte
deterministic regeneration, `--check` drift refusal, `--validate` acceptance
and refusal, missing-input refusal, mutated capture/probe refusal (unknown
status, non-zero rc, probe-source hash mismatch, stage order/count, missing
required tool availability, input hash mismatch, measured metric null,
unmeasured metric value), honest N/A/unmeasured labels, absence recording for
all seven required profiler tools, provenance sha256 verification and exposure
log 0.  Blob sizes of all added files were checked with `git ls-files -s` +
`git cat-file --batch-check`: largest is `87562` bytes, far below the 8 MiB
(8,388,608-byte) limit.  The generated receipt is deterministically derived
from committed inputs only and was integrated into the marginal-cost refresh
and performance-ambitions related measurements in the following commit.

## 8. Limits and honest nulls

- XCII.721 stages are reused committed measurements; no new HOL Light/kernel
  run was executed for this receipt.
- Probe runs are isolated standalone-tool runs on committed logical fixtures
  (sub-millisecond to millisecond); they are not HOL/kernel, coverage, reserve
  or end-to-end speed claims.
- Stage wall times use `Instant` from probe main entry; CPU user/sys come from
  `getrusage(RUSAGE_SELF)` (process CPU from exec, which can include loader
  work before the first marker and may quantize to zero on sub-tick stages).
  Wall values are not summed into a cross-stage total or speedup claim.
- Peak RSS is process VmHWM at stage end (monotonic); cap.sh sampled group
  peak is 0 for sub-500 ms processes and retained verbatim.
- Allocation counts are counting-global-allocator deltas for the probe process
  including included tool modules, not OS page counts.
- Cache misses are unmeasured (`perf`/heaptrack/DHAT/flamegraph absent;
  valgrind Cachegrind fails rc=132 on the host loader); no cache-miss claim.
- XCII.721 stage wall components are non-additive spans across process
  boundaries; no additive total is asserted.
- No `src/**` file changed; `exact_int.rs` and `linear_certificate.rs` are
  read-only `#[path]` includes.  No human proof file was read; proof exposure
  log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=4 elapsed_s=2.102 max_session_s=1.994 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
