# XCII.736 — Performance ambitions against measured baselines and literature references

T11.116.17 (P1).  This receipt records the reproducible report that maps
existing actual measurements from XCII.721 profiling, XCII.722–735 receipts/
tools and committed benchmarks to the six initial/stretch targets stated in
`TODO.md` T11.116.17, with explicit cold/warm/isolated scopes, sample sizes,
like-for-like flags, provenance sha256, honest nulls/blockers and comparative
algorithm/literature baselines.  No new performance measurement was run in this
task; the report aggregates committed files only.  No file under `src/`, no
frozen emitter/manifest/pin, no coverage row and no reserve population changed
or was used.  No human proof path was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines).  No coverage,
reserve, admission, soundness, trusted-base, HOL/kernel-speedup or external-code
performance claim is made; no external code was imported or inspected.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commits `9c6bb8a0` and `eef9ec82`
- supersedes: []
- superseded_by: null
- Task: T11.116.17 (P1), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.17, XCII.721–735,
  `tools/profile_sealed_check.py`, `tools/sparse_linear_bench.py`,
  `tools/incremental_dsfb_bench.py`, `tools/sealed_perf_gate.py`

Repository state line generated with `tools/receipt_state.sh` after the
implementation/refresh commits and before this receipt was added:

```text
base=eef9ec8218f80e663fffc81a059bd64a53339d5e branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added `tools/performance_ambitions_report.py`, its deterministic test suite
`tests/test_performance_ambitions_report.py` (13 tests), and the generated
report `research/axis-a/performance-ambitions.{json,md}`.  Every number is
parsed or derived from committed inputs (17 provenance entries with sha256;
`TODO.md` targets; XCII.721 profile JSON; XCII.722/723/727/729/730/731
receipts; XCII.724/725/729/732/733/734/735 JSON reports; exposure log).
Reported status against the stated targets: kernel startup is `gap` for the
matched single-obligation capture and `achieved_initial` only in
non-like-for-like/amortized comparisons; exact certificate is
`achieved_initial` on the two committed fixtures and `achieved_stretch` only on
the synthetic stress systems; relationship discovery is `achieved_initial` on
two fixtures (one below initial) and `gap` for stretch; peak memory is `gap`
(-50%/-90% not reached; legacy isolated RSS is explicitly null); end-to-end
sealed is `gap` like-for-like and `achieved_initial` only in the cross-scope
dev-vs-sealed component comparison; multi-task throughput is `gap` (below the
initial target; stretch unattempted).  Algorithm/literature baselines (Bareiss,
Markowitz, Dixon p-adic, Wiedemann/block Wiedemann, LinBox/FLINT/GMP/M4RI,
equality saturation/egg, verified computation) are marked reference-only or
internal-measured with `external_code_imported=false` and
`external_performance_claimed=false`.

## 2. Files added/changed

Digests are `sha256sum` outputs on the committed tree:

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/performance_ambitions_report.py` | deterministic aggregation/report generator (stdlib only, `--check`, no network/HOL) | 100,670 | `4fca2a218451bf3193ed61d8d4f551cf2d7ccf029d5d8844578d202b00a740a8` |
| `tests/test_performance_ambitions_report.py` | 13 tests: regeneration, drift refusal, target parsing, scope/status honesty, provenance hashes, literature no-import/no-external-claim | 14,116 | `c997c61f69f5de4298d16d10d652118cb20f6833b53bcc167dbe6ccd763d24a4` |
| `research/axis-a/performance-ambitions.json` | generated machine-readable report (all observations, provenance, baselines, related measurements) | 97,232 | `6d767831f173af9685958c0f182be39dfbf0b279a624cb071be5585509b9184b` |
| `research/axis-a/performance-ambitions.md` | generated human-readable report | 44,219 | `1e937ea3f33d67be9c75b8715adf479c7d2c5bf858e043903cbfb0d67476d792` |
| `research/receipts/xcii736-performance-ambitions.md` | this receipt | — | — |

No `src/**` file changed:

```text
$ git --no-pager diff --name-only b16fddbc eef9ec82 -- src | wc -l
0
```

## 3. Target mapping (actual generated summary)

The report parses the targets verbatim from `TODO.md` T11.116.17 and computes
status per observation; `like_for_like` means same workload, scope and
component.  Actual generated summary output:

```text
kernel_startup | target 10x/100x | best_like=gap | best_any=achieved_initial | init_like=false | stretch_like=false
exact_certificate | target 3x/30x | best_like=achieved_stretch | best_any=achieved_stretch | init_like=true | stretch_like=true
relationship_discovery | target 3x/20x | best_like=achieved_initial | best_any=achieved_initial | init_like=true | stretch_like=false
peak_memory | target -50%/-90% | best_like=gap | best_any=gap | init_like=false | stretch_like=false
end_to_end_sealed | target 5x/20x | best_like=gap | best_any=achieved_initial | init_like=false | stretch_like=false
multi_task_throughput | target 4x/32x | best_like=gap | best_any=gap | init_like=false | stretch_like=false
```

Key observations (verbatim from the generated report; full table and scope
notes in `research/axis-a/performance-ambitions.md`):

```text
kernel_startup | xcii721_dev_vs_xcii722_sealed_clean_arm_parent_init | like=false | ratio=19.781909 | status=achieved_initial
kernel_startup | xcii722_single_cold_vs_warm_capture_arm | like=true | ratio=0.974188 | status=gap
kernel_startup | xcii722_warm_additional_obligation_child_vs_cold_capture | like=false | ratio=13.340775 | status=achieved_initial
kernel_startup | xcii729_timed_library_load_before_after | like=false | ratio=14.727634 | status=achieved_initial
exact_certificate | xcii733_montmul_n4_auto_vs_legacy | like=true | ratio=17.399245 | status=achieved_initial
exact_certificate | xcii733_fold4_auto_vs_legacy | like=true | ratio=25.592097 | status=achieved_initial
exact_certificate | xcii733_fold4_markowitz_vs_legacy | like=true | ratio=29.161476 | status=achieved_initial
exact_certificate | xcii733_synthetic_sparse_120_auto_vs_legacy | like=true | ratio=1027.49759 | status=achieved_stretch
exact_certificate | xcii733_synthetic_rational_20_auto_vs_legacy | like=true | ratio=327.793188 | status=achieved_stretch
exact_certificate | xcii730_native_verify_vs_existing_find | like=false | ratio=9.456935 | status=achieved_initial
exact_certificate | xcii730_native_verify_vs_existing_reconstruction_check | like=false | ratio=0.911194 | status=gap
relationship_discovery | xcii734_fold4_missing_terminal_incremental_vs_full_recompute | like=true | ratio=1.720719 | status=gap
relationship_discovery | xcii734_montmul_n4_missing_net_top_incremental_vs_full_recompute | like=true | ratio=6.235696 | status=achieved_initial
relationship_discovery | xcii734_montmul_n4_missing_net_top12_incremental_vs_full_recompute | like=true | ratio=9.695929 | status=achieved_initial
relationship_discovery | xcii735_warm_median_incremental_vs_full_recompute | like=true | ratio=9.798035 | status=achieved_initial
relationship_discovery | xcii735_paired_fresh_process_median_speedup | like=true | ratio=8.145894 | status=achieved_initial
peak_memory | xcii735_cold_incremental_vs_full_recompute_rss | like=true | ratio=9.983221 | status=gap
peak_memory | xcii733_montmul_n4_auto_vs_dense_isolated_rss | like=true | ratio=3.92279 | status=gap
end_to_end_sealed | xcii721_dev_outer_capture_vs_xcii722_sealed_clean_cold_capture | like=false | ratio=18.210826 | status=achieved_initial
end_to_end_sealed | xcii722_single_obligation_warm_vs_cold_total | like=true | ratio=0.974188 | status=gap
multi_task_throughput | xcii723_decode_batch_serial_vs_parallel | like=true | ratio=3.837 | status=gap
```

(For `peak_memory` the report's `ratio` field is `reduction_percent`, i.e.
`9.983221%` and `3.92279%`, not an `x` speedup; the JSON field is
`reduction_percent`.)

## 4. Algorithm and literature references

`research/axis-a/performance-ambitions.json` records the baseline table with
explicit `external_code_imported=false` and `external_performance_claimed=false`
for every family:

- **Markowitz, Bareiss, dense rational, modular+CRT**: implemented in
  `tools/sparse_linear_cert.rs` and measured in XCII.733 (isolated tool
  medians; modular is not Dixon p-adic).
- **Dixon p-adic, Wiedemann/block Wiedemann, LinBox/FLINT/GMP/M4RI,
  equality saturation/egg**: reference only; not implemented, imported,
  inspected or benchmarked here.
- **Verified computation**: internal exact checkers/verifiers measured in
  XCII.730/733/735 (`tools/native_arith_check.rs`, exact residual verification);
  no external verified-computation system imported or benchmarked.

Related non-target measurements (XCII.724 instruction-effect cache hit/reuse,
XCII.725 lemma-cache reuse, XCII.729 proof-cost speedups, XCII.731 counterexample
detection timing, XCII.732 firing control, XCII.735 gate statistics) are
recorded in `related_measurements` with their sources and non-kernel scope.

## 5. Actual commands and outputs

Resource record before the runs (one heavy process at a time; the test runs
used the 4G cap, preflight `3 × 4G = 12G`; available 46G):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          79           1           0          42          46
Swap:            125           4         121
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme1n1p1  1.3T  1.2T  101G  93% /mnt/1tb_kingston
```

Report generation and check:

```text
$ python3 tools/performance_ambitions_report.py
performance_ambitions_report: wrote research/axis-a/performance-ambitions.json (97232 bytes)
performance_ambitions_report: wrote research/axis-a/performance-ambitions.md (44219 bytes)
$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
rc=0
```

Focused tests (first run had test-expectation failures fixed in the tool; the
final run below is rc=0):

```text
$ TEKMERION_CAP_LEDGER=.bench/t1111617/sessions.jsonl tools/cap.sh --timeout 120 4G -- python3 -m unittest tests.test_performance_ambitions_report -v
...
Ran 13 tests in 0.100s

OK
cap.sh: group=1500311 rc=0 sampled_group_peak_rss_kb=25096 max_process_vmhwm_kb=30788 elapsed_s=0.142
rc=0
```

Full Python discovery (after refreshing report provenance for the TODO edit;
the first full run failed only on the pre-refresh report drift and was rerun):

```text
$ TEKMERION_CAP_LEDGER=.bench/t1111617/sessions.jsonl tools/cap.sh --timeout 300 4G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 345 tests in 43.022s

OK (skipped=1)
cap.sh: preflight memory available_gb=46 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
cap.sh: group=1513009 rc=0 sampled_group_peak_rss_kb=391756 max_process_vmhwm_kb=350172 elapsed_s=43.098
rc=0
```

Session ledger summary (including nested cap invocations in tests; the two
nonzero records are the first focused-test expectation run and the first full
run before report provenance refresh):

```text
$ python3 tools/session_budget.py --ledger .bench/t1111617/sessions.jsonl
kernel_sessions=12 elapsed_s=88.600 max_session_s=44.037 nonzero_rc=2
```

Proof access/exposure (§4/§7):

```text
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Pre-commit checks (actual outputs; `receipt_lint` and dashboard check on the
tree after this receipt and TODO update; marginal-cost refresh is the separate
follow-up commit convention):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard_rc=0
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=55 measured_kernel_sessions=2680 measured_elapsed_s=104724.806 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
marginal_rc=0
```

Blob-size check over the implementation/report/receipt paths (all below the
8,388,608-byte limit; exact staged output recorded after staging):

```text
$ git ls-files -s -- TODO.md research/DASHBOARD.md research/dashboard.json research/receipts/xcii736-performance-ambitions.md research/axis-a/performance-ambitions.json research/axis-a/performance-ambitions.md tools/performance_ambitions_report.py tests/test_performance_ambitions_report.py | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn
1971618 TODO.md
100670 tools/performance_ambitions_report.py
97232 research/axis-a/performance-ambitions.json
67223 research/dashboard.json
44219 research/axis-a/performance-ambitions.md
41143 research/DASHBOARD.md
16559 research/receipts/xcii736-performance-ambitions.md
14116 tests/test_performance_ambitions_report.py
```

Max staged blob is `TODO.md` at 1,971,618 B < 8,388,608 B limit; the new report
JSON is 97,232 B and the new receipt is 16,559 B (both far below the limit).

## 6. Honest limits and open gaps

- **Existing measurements only.**  No new performance run was executed in this
  task; the report aggregates committed files and imputes nothing.
- **Kernel startup.**  Matched single-obligation warm vs cold is `gap`
  (`0.974188x`, honest null for a single obligation; parent init is paid once).
  The XCII.721 dev 639.580 s startup includes target-family `Mont_help` replay
  that sealed-clean mode refuses by policy; its comparison with sealed-clean
  parent init is explicitly not like-for-like.  No like-for-like same-task
  speedup reaches 10x/100x; proof-library load is 14.73x before/after but is not
  full kernel startup.
- **Exact certificate.**  Initial 3x reached on committed fixtures
  (`montmul_n4` auto 17.40x, `fold4` auto 25.59x, `fold4` markowitz 29.16x);
  stretch 30x reached only on synthetic stress systems (1/3 iterations), not on
  committed fixtures.  Native checker CLI verify is not a like-for-like
  speedup (checker vs reconstruction 0.91x at mixed process scope; legacy
  isolated RSS null).
- **Relationship discovery.**  Initial 3x reached on two of three committed
  logical fixtures (6.24x, 9.70x; `fold4_missing_terminal` 1.72x below);
  stretch 20x not reached anywhere.  Baseline is the prototype's internal
  `full_recompute`, not a historical solver; no HOL/kernel timing.
- **Peak memory.**  -50%/-90% not reached; best matched cold reduction is
  9.983221% (isolated tool) and solver-variant isolated reductions 0.35–3.92%.
  Legacy isolated RSS is explicitly null; no aggregate tree memory measurement.
- **End-to-end sealed.**  Like-for-like matched single-obligation warm vs cold
  is `gap` (0.974188x); the only initial-target-reaching comparison is
  cross-scope dev 656.391 s vs sealed-clean cold 36.044 s (18.21x), below
  stretch 20x and not the same workload.  No x86 cold baseline or large-scale
  sealed run.
- **Multi-task throughput.**  Measured 8-job decode/warm demo is 3.837x, below
  initial 4x; stretch 32x unattempted.  Worker pool is bounded to 4 by the
  stated 16G/4G budget on this host; no full-kernel-obligation parallel
  throughput or x86 batch timing.
- **No external performance claim.**  External algorithm/library names are
  references only; no external code was imported or inspected and no external
  performance is claimed.  No coverage, reserve, admission, soundness or G3
  closure claim is made; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=12 elapsed_s=88.600 max_session_s=44.037 nonzero_rc=2
<!-- END TEKMERION_HARNESS_SESSIONS -->
