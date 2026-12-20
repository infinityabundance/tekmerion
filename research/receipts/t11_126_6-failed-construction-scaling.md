# T11.126.6 — Permanent failed-construction scaling benchmark

- **Task:** T11.126.6 (P0) — permanent failed-construction scaling benchmark.
- **Starting point:** `staging` at `5392d7f2`; the orchestrator handles git and
  publishing, and this work changed only the files listed below.
- **Scope:** a permanent HOL Light benchmark harness that measures 1, 10, 100,
  1,000 and 10,000 failed constructions through the shipped bounded bridge
  certificate path, mixed successful/failed constructions (retained knowledge
  and drop control), and repeated immutable snapshot restoration.
- **Constraints observed:** no answer text, protected proof path, `.bench/ml_files`
  or `.bench/toplevel-thms/*.ml` was read, listed or modified;
  `research/axis-a/proof-consultations.jsonl` remains 0 lines
  (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`); pinned,
  frozen, sealed and historical evidence were not modified; one heavy process
  at a time; all heavy runs went through `tools/cap.sh` at 4G; no network was
  used.
- **Evidence directory:** `research/receipts/t11_126_6-measurements/` (all
  committed blobs < 8 MiB; the 17,719,079-byte raw log is referenced by path,
  size and SHA-256 in `raw_log_reference.txt`).

## Files added

| File | Purpose |
|---|---|
| `tools/failed_construction_benchmark.py` | Permanent CLI harness, HOL script assembler, parser, scaling regression, abandoned-vs-legitimate separation, declared tolerance gate (exit 3 on gate failure). |
| `tests/failed_construction_benchmark_driver.ml` | OCaml driver concatenated after `tools/tomont_memory_probe.ml` (as module `Tek_mem_probe`), `tests/bridge_fwd_cert_shim.ml`, and the verbatim `FWD_CERT_STANDALONE` block of `tools/bridge_fwd_mont.ml`. |
| `tests/test_failed_construction_benchmark.py` | Focused fast tests for parser, regression, failure classification, gate pass/fail, legitimate-growth separation, script assembly and structural use of the real bridge block. |
| `research/receipts/t11_126_6-failed-construction-scaling.md` | This receipt. |
| `research/receipts/t11_126_6-measurements/` | Compact evidence, index below. |

`tools/tomont_memory_probe.ml`, `tools/bridge_fwd_mont.ml`, `tools/bridge.ml`,
`tools/memory_ledger.py`, the existing selftest assets and all pinned
baselines/thresholds were left unchanged.

## Harness design

`tools/failed_construction_benchmark.py` generates one HOL Light toplevel
script containing:

1. `#load "unix.cma";;` and `tools/tomont_memory_probe.ml` wrapped as module
   `Tek_mem_probe` (verbatim probe source, no probe change);
2. `tests/bridge_fwd_cert_shim.ml`;
3. the verbatim `BEGIN/END FWD_CERT_STANDALONE` block from
   `tools/bridge_fwd_mont.ml`;
4. a generated configuration prefix (`fcb_*`) and
   `tests/failed_construction_benchmark_driver.ml`.

Each `fail_<N>` case constructs a fresh synthetic closure per step (default 9
linear integer hypotheses, 1 variable, 60 construction tree nodes) and calls
the shipped `fwd_prove_imps` dispatcher with an unprovable goal. With more
than 8 assumptions this enters the bounded explicit certificate construction
(`fwd_linear_cert_prove`) and fails closed with a 77-byte
`FWD_CERT_NOMATCH` message on every step; the failure path includes the
T11.124.2 `fwd_reclaim_after_failure` helper and bounded message truncation.
It is not a no-op guard: each step runs the certificate construction attempt.

Each mixed case alternates failed and successful constructions at the same N.
Success constructions are real kernel-checked theorems verified in the driver:
no hypotheses, conclusion alpha-equivalent to the stacked implication,
axiom stamps contained in `[1;2;3]`, modus ponens over the assumptions reaches
the goal, and resulting hypotheses are drawn only from the assumptions.
`mixed_retain_<N>` appends each verified theorem to persistent knowledge;
`mixed_drop_<N>` performs the identical verified constructions and drops them
(the abandoned-state control).

The restoration case takes an immutable/persistent snapshot of the retained
theorem list plus the HOL kernel fingerprint (counts and digests of constants,
axioms and definitions). Each cycle runs one failed and one successful
construction, then restores the snapshot by resetting the persistent list
reference (an O(1) immutable rollback boundary), verifies the snapshot count,
knowledge digest and kernel fingerprint, and optionally forces a full major GC
before measuring. Decision 0017 explicitly does not serialize HOL theorem
values, and `tools/math_state_snapshot.py` is a standalone synthetic
nine-layer prototype not wired to HOL theorem values; the immutable
theorem-list snapshot plus kernel-fingerprint verification is therefore the
closest available real transaction/rollback boundary.

Per step the driver emits `FCB_STEP` with baseline live heap, post-attempt
quick live heap, sampled post-full-GC live heap, sampled peak live heap,
post-attempt RSS/VmHWM, reserved heap (`heap_words`), high-water reserved heap
(`top_heap_words`), cumulative process allocation bytes, step allocation,
elapsed time, failure prefix/length, success/restore verification flags,
retained theorem count, retained/conclusion tree node counts, reclaim count
and major-collection count. At case begin/end the driver calls the existing
probe `Tek_mem_probe.stage_terms`, which emits full `TEK_MEM` checkpoint rows
including GC live/full-live bytes, reserved heap, RSS, unique/total term node
counts, node bytes and sharing ratio.

**Bounded probe sample:** passing all 5,000 retained conclusions to the
probe's term-graph walk made the 10,000 mixed case superlinear (the probe's
shallow term hash produced long bucket chains at that root count). The driver
therefore passes at most 64 retained theorem conclusions plus one sample goal
to probe checkpoints and tracks the full retained conclusion tree-node count
incrementally (`knowledge_nodes` / `retained_tree_nodes`). The probe source
and its pinned source hash were not changed. At mixed N=10/100 the sample is
all retained roots (5/50); at 1,000 and 10,000 it is bounded to 64 and the
probe rows plateau at 3,853 unique / 5,451 total nodes while
`retained_tree_nodes` grows linearly to 425,000.

**Declared gate tolerances** (bytes, in the tool and in the report JSON):

| Tolerance | Value | Meaning |
|---|---:|---|
| `max_live_bytes_per_failure` | 512 B/failure | Post-full-GC live growth slope across failed-only N; also mixed-drop abandoned slope. |
| `max_total_live_bytes` | 2,097,152 B | Absolute post-full-GC live delta bound per failed/mixed-drop case and restoration deviation base. |
| `max_fail_message_bytes` | 1,024 B | Every failed construction message must be bounded. |
| `max_restore_slope_bytes_per_cycle` | 512 B/cycle | No cumulative trend in post-restore live heap. |
| `max_restore_abs_delta_bytes` | 2,097,152 B | Post-restore live heap must return near baseline. |
| `max_legit_bytes_per_retained_theorem` | 4,194,304 B/theorem | Legitimate retained knowledge growth must remain proportional and bounded. |

The gate also fails on any missing case/done line, runner errors, failure
prefix other than `FWD_CERT_NOMATCH`, wrong failure classification, unverified
success, restore verification failure, retained-count mismatch, or kernel
fingerprint change.

## Commands and verbatim results

### Host memory before the full run

```text
$ free -g
```

```text
              total        used        free      shared  buff/cache   available
Mem:             125         109           1           0          15          16
Swap:            125           7         117
```

### Full benchmark run (capped 4G)

Exact command (outer `tools/cap.sh`; the harness also launches the HOL session
through `tools/cap.sh --timeout 850 4G`):

```bash
free -g | tee .bench/t11_126_6/free_before_full.txt && \
tools/cap.sh --timeout 900 4G -- \
  python3 tools/failed_construction_benchmark.py \
    --n-list 1,10,100,1000,10000 \
    --mixed-n-list 10,100,1000,10000 \
    --restore-iterations 100 \
    --cap 4G --timeout 850 \
    --workdir .bench/t11_126_6/run_full \
    --out .bench/t11_126_6/report_full.json
```

Actual stdout/stderr (`measurements/full_stdout.txt`; outer `cap.sh`
`sampled_group_peak_rss_kb=200124`, inner `138504`, both far below 4G):

```text
cap.sh: preflight memory available_gb=16 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
case                       n      fail/succ  retained  base_MB  end_MB  delta_KB  peak_MB  rss_MB  top_MB  alloc_MB  sec     probe_nodes
fail_1                         1  1/0               0    50.35   50.35       0.1    50.37   129.3  105.69       2.1    0.11  11/11
fail_10                       10  10/0              0    50.35   50.35       0.1    50.37   129.3  105.69      20.2    0.60  11/11
fail_100                     100  100/0             0    50.35   50.35       0.1    50.53   129.3  105.69     201.6    0.87  11/11
fail_1000                   1000  1000/0            0    50.35   50.35       0.1    52.06   129.3  105.69    2015.7    3.47  11/11
fail_10000                 10000  10000/0           0    50.35   50.35       0.1    66.75   129.3  105.69   20157.1   29.41  11/11
mixed_drop_10                 10  5/5               0    50.35   50.35       0.1    50.37   129.3  105.69      22.5    0.61  11/11
mixed_drop_100               100  50/50             0    50.35   50.35       0.1    50.52   129.3  105.69     224.2    0.91  11/11
mixed_drop_1000             1000  500/500           0    50.35   50.35       0.1    52.15   129.3  105.69    2242.0    3.86  11/11
mixed_drop_10000           10000  5000/5000         0    50.35   50.35       0.1    68.17   129.3  105.69   22419.7   33.67  11/11
mixed_retain_10               10  5/5               5    50.35   50.36      10.3    50.37   129.3  105.69      22.5    0.61  313/436
mixed_retain_100             100  50/50            50    50.35   50.45     104.9    50.60   129.3  105.69     224.3    0.92  3013/4261
mixed_retain_1000           1000  500/500         500    50.35   51.38    1054.4    53.00   129.3  105.69    2242.5    3.91  3853/5451
mixed_retain_10000         10000  5000/5000      5000    50.35   60.65   10546.9    77.67   129.3  105.69   22424.6   34.34  3853/5451
restore_100                  100  100/100           1    50.35   50.35       0.3    50.61   129.3  105.69    2613.3   15.54  73/96

scaling failed construction: live_slope=0.00 B/failure (r2=1.0000), peak_slope=1717.45 B/failure, elapsed_slope=0.002897 s/failure, max_delta=64 B
scaling mixed-drop control: slope=0.00 B/step (r2=1.0000), max_delta=96 B
mixed n=10: retained_thms=5 retained_tree_nodes=425 probe_sample_roots=6 legit_growth=10440 B (2088.0 B/theorem), abandoned_delta=96 B
mixed n=100: retained_thms=50 retained_tree_nodes=4250 probe_sample_roots=51 legit_growth=107344 B (2146.88 B/theorem), abandoned_delta=96 B
mixed n=1000: retained_thms=500 retained_tree_nodes=42500 probe_sample_roots=65 legit_growth=1079608 B (2159.216 B/theorem), abandoned_delta=96 B
mixed n=10000: retained_thms=5000 retained_tree_nodes=425000 probe_sample_roots=65 legit_growth=10799968 B (2159.9936 B/theorem), abandoned_delta=96 B
restoration restore_100: cycles=100 verified=100 max_abs_delta=352 B slope=0.00 B/cycle mean_restore=94.795 ms final_delta=352 B
gate: PASS (tolerances: {"max_fail_message_bytes": 1024, "max_legit_bytes_per_retained_theorem": 4194304, "max_live_bytes_per_failure": 512, "max_restore_abs_delta_bytes": 2097152, "max_restore_slope_bytes_per_cycle": 512, "max_total_live_bytes": 2097152})
cap.sh: group=3103789 rc=0 sampled_group_peak_rss_kb=200124 max_process_vmhwm_kb=152024 elapsed_s=171.550
```

Inner cap line parsed from the raw log
(`measurements/failed_construction_benchmark.json`):

```text
cap.sh: group=3103837 rc=0 sampled_group_peak_rss_kb=138504 max_process_vmhwm_kb=132452 elapsed_s=171.003
```

### Failed-construction scaling table

All values from `measurements/failed_construction_benchmark.json` (per-case
summaries; raw per-step rows are in the referenced raw log).

| N | failures | baseline live (B) | post-full-GC end live (B) | live delta (B) | peak sampled live (B) | max RSS (kB) | top heap (B) | case allocation (B) | elapsed (s) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1 | 52,796,120 | 52,796,184 | 64 | 52,816,400 | 132,440 | 110,825,512 | 2,168,784 | 0.106 |
| 10 | 10 | 52,796,120 | 52,796,184 | 64 | 52,816,400 | 132,440 | 110,825,512 | 21,192,408 | 0.604 |
| 100 | 100 | 52,796,128 | 52,796,192 | 64 | 52,981,832 | 132,440 | 110,825,512 | 211,410,720 | 0.869 |
| 1,000 | 1,000 | 52,796,128 | 52,796,192 | 64 | 54,584,512 | 132,440 | 110,825,512 | 2,113,664,408 | 3.472 |
| 10,000 | 10,000 | 52,796,128 | 52,796,192 | 64 | 69,991,728 | 132,452 | 110,825,512 | 21,136,216,256 | 29.413 |

Regression (OLS on the five N points):

| Quantity | Slope | Intercept | R² |
|---|---:|---:|---:|
| post-full-GC live delta vs N | **0.00 B/failure** | 64 B | 1.0000 |
| sampled peak live vs N | 1,717.45 B/failure | 52,821,665 B | 0.99999 |
| max RSS vs N | 0.0012 kB/failure | 132,439.7 kB | 0.9908 |
| elapsed vs N | 0.002897 s/failure | 0.4547 s | 0.9997 |

Failure classification: every failure in every case used `FWD_CERT_NOMATCH`
(1/1, 10/10, 100/100, 1,000/1,000, 10,000/10,000; mixed cases 500/500 and
5,000/5,000), maximum failure message length 77 bytes, `fail_class_bad=0`,
`FCB_DONE errors=0`, kernel fingerprint unchanged
(`c=303,a=3,d=263,cd=b5a43f0376c5593c5f77e17f4aad0d5a,dd=cd7cea3e18fd46bd1afdf8e107cc48a0`).

The `+64 B` end delta is a constant across N=1 through N=10,000 (the same
post-GC heap state before and after a case, within a 64-byte live-word
granularity), not a per-failure trend. The sampled peak live heap (`Gc.quick_stat`
`live_words` at step boundaries) rises within a case because unreachable
transient closures await the normal OCaml major-GC schedule; the sampled
post-full-GC live heap remains 52,796,368–52,796,384 B and RSS/VmHWM stays
132,440–132,452 kB, and top reserved heap stays 110,825,512 B for all N. The
mixed-drop control at 10,000 steps (5,000 failed + 5,000 verified successes,
all declarations dropped) ends with a 96-byte live delta and the same constant
peak/RSS/top-heap bounds.

### Legitimate knowledge vs abandoned construction state

| N | retained theorems | retained tree nodes | probe end sample roots | retained live delta (B) | dropped-control delta (B) | legitimate growth (B) | B/retained theorem |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 5 | 425 | 6 | 10,536 | 96 | 10,440 | 2,088.0 |
| 100 | 50 | 4,250 | 51 | 107,440 | 96 | 107,344 | 2,146.9 |
| 1,000 | 500 | 42,500 | 65 | 1,079,704 | 96 | 1,079,608 | 2,159.2 |
| 10,000 | 5,000 | 425,000 | 65 | 10,800,064 | 96 | 10,799,968 | 2,160.0 |

Retained successful results grow linearly with the number of retained
theorems (~2.16 kB/theorem; 10.8 MB at 5,000 theorems, 425,000 retained
conclusion tree nodes), while the matched dropped control is flat at 96 B
(abandoned-state slope 0.00 B/step, `abandoned_delta_bytes=96`). Probe
checkpoint node counts for the bounded retained sample grow from 313/436
nodes at N=10 (5 theorems) to 3,013/4,261 at N=100 (50 theorems) and plateau
at 3,853/5,451 at the 64-sample cap for N=1,000 and N=10,000
(`measurements/failed_construction_benchmark.json`).

### Repeated snapshot restoration

`restore_100` runs 100 cycles, each one failed + one verified successful
construction followed by immutable snapshot restoration and kernel-fingerprint
verification, with full major GC at restore:

| Metric | Value |
|---|---:|
| restore cycles / verified | 100 / 100 |
| baseline live (B) | 52,798,272 |
| post-restore live (min = max, B) | 52,798,624 |
| max absolute delta from baseline (B) | 352 |
| post-restore slope (B/cycle) | 0.00 |
| final delta (B) | 352 |
| mean restore elapsed (ms) | 94.795 |
| max restore elapsed (ms) | 98.066 |
| end live delta (B) | 336 |
| final snapshot verified | 1 |
| retained seed theorems / tree nodes | 1 / 85 |

The restore cycle time is dominated by the forced full major GC used to make
post-restore live heap directly comparable to the clean baseline; no cumulative
retention trend appears (slope 0.00 B/cycle, max deviation 352 B over 100
cycles).

### Growth diagnosis

No retaining reference or source-level retention defect was found in the
shipped bridge/probe/driver path, so no source retention fix was made. The
only growth observed is:

1. **Legitimate retained mathematical knowledge** in `mixed_retain`:
   proportional to retained theorem count (~2,160 B/theorem, 425,000 tree nodes
   at 5,000 theorems), absent in the matched drop control (96 B constant).
2. **Bounded runtime heap/GC lag** in sampled peak quick live: rises within a
   case to 69,991,728 B at N=10,000 but returns to a 64 B constant end delta
   after full GC, with constant RSS (132,452 kB) and constant top reserved heap
   (110,825,512 B).
3. **Bounded snapshot overhead**: 352 B maximum post-restore deviation over
   100 cycles, zero slope.

The probe-sampling cost at large retained root sets was a benchmark harness
issue (superlinear probe term-graph walk on thousands of roots), fixed in the
benchmark driver by bounding the probe sample to 64 retained conclusions while
counting all retained conclusion tree nodes incrementally.

## Tests

### Focused Python tests

Exact command:

```bash
python3 -m unittest tests.test_failed_construction_benchmark tests.test_bridge_fwd_cert -v
```

Actual output (`measurements/unittest_output.txt`):

```text
test_analyze_and_gate_pass_bounded (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_analyze_and_gate_pass_bounded) ... ok
test_declared_tolerances_and_failure_prefix (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_declared_tolerances_and_failure_prefix) ... ok
test_extract_named_block_refuses_missing_or_duplicate (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_extract_named_block_refuses_missing_or_duplicate) ... ok
test_gate_rejects_failure_unbounded_or_wrong_class (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_gate_rejects_failure_unbounded_or_wrong_class) ... ok
test_gate_rejects_kernel_fingerprint_change_and_errors (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_gate_rejects_kernel_fingerprint_change_and_errors) ... ok
test_gate_rejects_missing_success_verification_and_restore (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_gate_rejects_missing_success_verification_and_restore) ... ok
test_gate_rejects_unbounded_abandoned_growth (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_gate_rejects_unbounded_abandoned_growth) ... ok
test_kv_parser (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_kv_parser) ... ok
test_legitimate_growth_is_reported_not_failed (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_legitimate_growth_is_reported_not_failed) ... ok
test_linear_regression_and_bounded_slope (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_linear_regression_and_bounded_slope) ... ok
test_parser_handles_hol_prompt_and_cap_lines (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_parser_handles_hol_prompt_and_cap_lines) ... ok
test_script_assembly_uses_real_block_probe_and_driver (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_script_assembly_uses_real_block_probe_and_driver) ... ok
test_summarize_report_contains_table_and_gate (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_summarize_report_contains_table_and_gate) ... ok
test_cli_parse_only_gate_exit_codes (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_cli_parse_only_gate_exit_codes) ... ok
test_probe_roots_are_bounded_in_driver (tests.test_failed_construction_benchmark.FailedConstructionBenchmarkTests.test_probe_roots_are_bounded_in_driver) ... ok
test_bool_fact_rows_and_inequalities_are_threaded (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bool_fact_rows_and_inequalities_are_threaded) ... ok
test_bounded_binary_force_aggregate_is_generic_and_capped (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bounded_binary_force_aggregate_is_generic_and_capped) ... ok
test_bridge_call_sites_route_through_dispatcher (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bridge_call_sites_route_through_dispatcher) ... ok
test_certificate_block_is_generic (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_certificate_block_is_generic) ... ok
test_failed_proof_reclaims_transient_heap_and_bounds_message (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_failed_proof_reclaims_transient_heap_and_bounds_message) ... ok
test_force_atom_decides_outside_and_never_probes (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_force_atom_decides_outside_and_never_probes) ... ok
test_general_int_arith_only_behind_guard (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_general_int_arith_only_behind_guard) ... ok
test_guard_threshold_and_diagnostics (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_guard_threshold_and_diagnostics) ... ok
test_integer_rounding_and_decide_are_generic (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_integer_rounding_and_decide_are_generic) ... ok
test_linear_contradiction_is_bounded_and_fail_closed (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_linear_contradiction_is_bounded_and_fail_closed) ... ok
test_markers_unique (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_markers_unique) ... ok
test_selftest_assets (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_selftest_assets) ... ok
test_trace_harness_anchors_match_once (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_trace_harness_anchors_match_once) ... ok
test_word_linearisation_structural (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_word_linearisation_structural) ... ok

----------------------------------------------------------------------
Ran 29 tests in 0.083s

OK
```

### OCaml kernel selftest (unchanged assets; re-run)

Exact command:

```bash
tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

Actual output (`measurements/selftest_output.txt`; `free -g` before this run
is `measurements/free_before_selftest.txt` with available 16 GiB):

```text
cap.sh: preflight memory available_gb=16 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=140 failures=0)
cap.sh: group=3117637 rc=0 sampled_group_peak_rss_kb=273008 max_process_vmhwm_kb=239224 elapsed_s=63.610
```

## Receipt lint

```text
$ python3 tools/receipt_lint.py
```

```text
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

## Honest limitations

- The 10,000-construction case uses a small synthetic 9-hypothesis linear
  closure per failure, not 10,000 full P384 proof runs; the failure is the real
  bounded certificate path (`fwd_prove_imps` → bounded certificate →
  `FWD_CERT_NOMATCH`) with bounded failure message and failure-path reclaim
  helper present, but it does not exercise the general `INT_ARITH_TAC`
  transient-search failure reproduced in T11.124.2 (which took ~10.7 s per
  failure and was not repeated 10,000 times).
- Sampled peak live heap is `Gc.quick_stat` at step boundaries, not an
  intra-step live high-water; it includes unreachable floating garbage awaiting
  major GC. The full-GC end live delta and constant RSS/top-heap bounds are the
  retention evidence.
- The probe term-graph node counts are computed on at most 64 retained
  conclusions plus a sample goal (probe graph traversal became superlinear on
  thousands of roots); full retained conclusion tree-node counts are tracked
  incrementally by the driver. The sample is all retained roots at N=10 and
  N=100, and a bounded recent subset at N=1,000 and N=10,000.
- The restoration boundary is an immutable persistent theorem-list snapshot
  with digest and HOL kernel constants/axioms/definitions fingerprint
  verification, not serialized HOL kernel state (decision 0017 explicitly
  forbids/does not implement marshaling theorem values; the
  `tools/math_state_snapshot.py` prototype is not wired to HOL theorem values).
  Decision 0017 and all sealed/frozen evidence were left untouched.
- No source-level retention leak was found, so no proof-semantics or probe
  change was made; the declared gate tolerances are the benchmark's explicit
  policy, not an external pinned baseline. A future run that exceeds the
  tolerances exits non-zero (exit 3) with the failing case/slope named.
- The raw 17,719,079-byte per-step log is kept out of band under `.bench/` and
  referenced by path/size/SHA-256 in
  `measurements/raw_log_reference.txt`; the committed report JSON contains the
  compact per-case summaries, scaling points, restoration series and gate.

## Evidence index

| File | Bytes | SHA-256 |
|---|---:|---|
| `failed_construction_benchmark.json` | 73,687 | `ee4f8995463281a442ac35d09f6696d07a2a967b25e501f551ea4b7b9b7c71bd` |
| `full_stdout.txt` | 3,410 | `b25b766da772d8666f292bb65cd70b857f855739359fd9d20c6df92a46932bf1` |
| `free_before_full.txt` | 207 | `5f6ac61f60f9bf624c754d2117ed7b0df90896dd653790d489d47fd758651d15` |
| `free_before_selftest.txt` | 207 | `84ad0d5b8c8b57a58c44230750b1bf70e061e298dcd8f564c14e4ee910c73820` |
| `unittest_output.txt` | 4,694 | `12bc7633eca39eb5652983fa74f3200f83aeec9f3de9e5bd7f87de3e3506f2e5` |
| `selftest_output.txt` | 319 | `0e111a35581d16eec1b204fddb38edcd33ac3b098d19ca43d478cc080557ef4e` |
| `raw_log_reference.txt` | 823 | `a0928d20586846c35d17c17857e8da87470f3906a801e32d10113bf855c1d66b` |
| `receipt_lint_output.txt` | 657 | `e5195396efc7f3699c409e27443d4fb311e26130b6a9106d90e7043779833ffc` |

The out-of-band raw log has 17,719,079 B and SHA-256
`db477c20590c4034b98a86151fc4d6f8acd67e1a170e3e17dd105891ae48fe92`.
