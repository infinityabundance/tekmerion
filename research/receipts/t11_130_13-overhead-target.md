# T11.130.13 — Observability overhead target: optimized canonical NDJSON encoder (receipt)

- **Task:** T11.130.13 (P1) — meet the `<1%` observability overhead target by lowering
  allocation in the execution-event encoding/sampling path (single-pass NDJSON writer,
  reusable buffers, batch `/proc` reading), measure honestly with multiple iterations,
  keep semantic transparency and all tests green.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `7bc3a7e3`
  ("T11.134.13: CLI acceptance audit with targeted field, recovery and composition fixes").
- **Authority / scope:** native Rust, JSON and Markdown only. No new crate dependency, no
  network, no new verdict path or trusted component. The independent checker verdict path
  (`crate::native::check` / `crate::native::lrat::check` via `refcheck`) is unchanged.
  No `.py` file was created, edited, renamed or deleted (`python-files-status.txt`, 0 bytes).
  Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml`) and answer text were not opened.
  `research/axis-a/proof-consultations.jsonl` remains 0 lines
  (`proof-consultations-lines.txt`). Repository history was not modified by this task; the
  working tree is left for orchestrator verification and publication.
- **Measurements:** `research/receipts/t11_130_13-measurements/`.

## 1. Optimization approach and why event semantics are unchanged

Before this change, `ExecutionEvent::to_ndjson_line` built a full `Json` tree via
`to_json`: a top-level `BTreeMap<String, Json>` plus nested `BTreeMap`s for `progress`,
`eta`, `resources`, `mathematical_progress` and `error`, cloning strings and allocating a
`String` per map key, then encoded that tree into another `String` (and the benchmark wrapped
it with `format!("{}\n", ...)`). That is several hundred short-lived heap allocations per
event (nine events per benchmark run).

Changes:

- `src/tools/json.rs` — additive public helpers on the existing canonical encoder:
  `write_into(&Json, &mut String)` (same bytes as `encode`), `write_quoted(&str, &mut String)`
  and `write_number(f64, &mut String)` (the exact `Json::Num` rule: finite uses Rust
  `f64::to_string`, non-finite becomes `null`). `encode_into` now calls `write_number`, so
  there is one number-formatting implementation.
- `src/tools/execution_event.rs` — `ExecutionEvent::write_ndjson_into(&self, &mut String)`
  emits the same canonical object directly, with keys in `BTreeMap` sort order and values
  formatted by the same helpers, without building any intermediate `Json`/`BTreeMap` tree.
  `to_ndjson_line()` now uses it with a pre-sized buffer, and `RunStore::append_event` writes
  the line into one reusable `String`. `to_json()`, the public struct fields, event identity
  (`ev-<16 hex>` from `sha256("{run_id}:{sequence}")`), schema
  (`schemas/tekmerion.execution-event.v1.json`) and all values are unchanged. The default
  absent-`mathematical_progress` literal is byte-identical to the previous
  `MathematicalProgress::unavailable("not recorded for this event", "event.metrics")`
  serialization.
- `src/tools/proc.rs` — `ResourceSampler` owns one reusable `Vec<u8>` and reads
  `/proc/self/status` into it via `sample_self_memory_into`; values (`VmRSS`, `VmHWM`,
  `VmSize` in kB × 1024) and the 10 Hz cache/age disclosure are unchanged. The public
  `sample_self_memory()` keeps its previous signature and behavior.
- `src/tools/cli_support.rs` — the benchmark still constructs one `ExecutionEvent` per real
  `refcheck` stage, samples `/proc/self/status` through `ResourceSampler`, encodes the event
  with `write_ndjson_into` into one reusable per-iteration buffer, and appends the line to
  `events.ndjson` for every stage (no `fsync`, as before). Two benchmark-methodology changes
  make the comparison fair and the reported event payload truthful:
  1. both the uninstrumented and instrumented paths are warmed up once without timing, and
     the timed loop alternates order (even iterations plain then instrumented, odd iterations
     instrumented then plain) so host load/frequency drift does not bias one side;
  2. the synthetic benchmark event's `elapsed_ms` now records the real
     `stage_result.millis()` for that stage instead of reusing the previous outer plain-run
     elapsed value. Fields, schema and ordering are unchanged.
  Output fields of `tekmerion bench` are unchanged (`schema`, `fixture`, `fixture_bytes`,
  `fixture_sha256`, `iterations`, `workload`, `uninstrumented`, `instrumented`,
  `instrumentation`, `overhead_mean_percent`, `overhead_median_percent`, `target_percent`,
  `meets_target`, `note`), and `meets_target` remains
  `overhead_mean_percent < target_percent` (1.0).

Byte parity is proven by tests over representative events (minimal/empty optionals,
`Progress::unavailable`, `Eta` with values, populated `error`/`detail`/`resources`,
`metrics` with nested JSON, `reused_from`, exact `UInt`, unicode/escape/control characters,
populated `mathematical_progress`, non-finite numbers) against
`json::encode(&event.to_json())`, plus exact JSON round-trip via `parse_exact` and typed
parse checks. Schema validity and semantic equivalence of instrumented vs uninstrumented
diagnosis are also tested on real fixture events.

No new workload was added: `research/fixtures/native-arith/montmul_n4.cert` is a native
arith certificate (`tekmerion-native-arith-cert/v1`), not accepted by `refcheck::diagnose`
(which accepts `tekmerion-native-cert v1`), so the benchmark keeps the committed valid
fixture `tests/fixtures/native/sub_add_64.cert` (231,932 B, 9 native stages). No schema
baseline update was required (no schema file changed).

## 2. Files changed / added

Modified:
- `src/tools/json.rs` — additive canonical writer helpers (`write_into`, `write_quoted`, `write_number`).
- `src/tools/execution_event.rs` — single-pass `write_ndjson_into`, reused buffer in `to_ndjson_line`/`append_event`, module tests for byte parity/schema/buffer reuse.
- `src/tools/proc.rs` — reusable read buffer for `/proc/self/status` sampling, identical values/cache semantics.
- `src/tools/cli_support.rs` — benchmark uses the direct writer with a reused line buffer, warms both paths, alternates order, records real stage elapsed in synthetic events.

Added:
- `tests/t11_130_13_overhead_target.rs` — 3 integration tests: byte parity + schema + semantic equivalence on real instrumentation, benchmark honesty/workload/statistics, real `/proc` sampling and unavailable-not-zero.
- `research/receipts/t11_130_13-overhead-target.md` and `research/receipts/t11_130_13-measurements/**`.

No `Cargo.toml`/`Cargo.lock` change; no new dependency; no `.py` change; no new trusted
component.

## 3. Environment, resources, and honest measurement record

Host memory (`free-g-before.txt`, at task start):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         107          14           1           5          17
Swap:            125         125           0
```

The host fluctuated between 16 and 19 GiB `available` during this task. Under the
mandatory 3× preflight, 6G was allowed only when available ≥ 18 GiB and refused otherwise;
8G was refused (`cap-8g-refusal.txt`):

```text
cap.sh: REFUSE: available=19G (19922944 kB) < 3x requested cap (8388608 kB; need 25165824 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=19 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=refuse override=0
```

Two capped 5G builds failed in the archive step under `RLIMIT_AS` (actual output in
`build-after-capped-5g.txt` and `build-final-capped-5g.txt`):

```text
error: failed to build archive at `/mnt/1tb_kingston/Tekmerion/target/debug/deps/libtekmerion-ebf4ce637edaa4da.rlib`: failed to map object file: Cannot allocate memory (os error 12)
cap.sh: group=1711350 rc=101 sampled_group_peak_rss_kb=4074780 max_process_vmhwm_kb=4131072 elapsed_s=52.195
```

The final debug build and tests ran under 6G when the 3× preflight allowed it
(`build-final-capped-6g.txt`, `tests-required.txt`, `tests-unit-encoder.txt`); the
benchmark binary runs ran under 5G (`bench-final-*.txt`). Final build:

```text
$ tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_INCREMENTAL=0 cargo build -j1 --offline --bin tekmerion
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 53.98s
cap.sh: group=1796311 rc=0 sampled_group_peak_rss_kb=4027768 max_process_vmhwm_kb=4117804 elapsed_s=54.060
```

Release profile was not built or measured here (T11.133.10 recorded an LLVM OOM under the
8G cap); all benchmark numbers below are the debug target profile
(`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16`).

### 3.1 Before (baseline binary, before the encoder change)

`bench-before-15iter-5g.txt` — command:

```text
$ tools/cap.sh --timeout 900 5G -- target/debug/tekmerion bench --iterations 15 --format json --state-dir <tmp>
cap.sh: preflight memory available_gb=18 requested_cap_kb=5242880 required_available_kb=15728640 safety_factor=3 verdict=allow override=0
{"fixture":"/mnt/1tb_kingston/Tekmerion/tests/fixtures/native/sub_add_64.cert","fixture_bytes":231932,...,"instrumented":{"max_ms":25.303,"mean_ms":24.85,"median_ms":24.764,"min_ms":24.445},"iterations":15,"meets_target":false,...,"overhead_mean_percent":1.438,"overhead_median_percent":1.089,"schema":"tekmerion.benchmark/1","target_percent":1,"uninstrumented":{"max_ms":24.959,"mean_ms":24.497,"median_ms":24.498,"min_ms":24.042},...}
```

Baseline absolute overhead: **+0.353 ms** per run (mean), 1.438% mean / 1.089% median,
`meets_target=false`. Earlier receipts recorded 1.084% (T11.133.10, 7 iterations) and 1.11%
mean / 2.1% median (T11.134.13, 7 iterations), consistent in direction.

### 3.2 After (final binary, optimized encoder)

Final 31-iteration runs (the largest sample set; `bench-final-31iter-run{1,2,3}.txt`), all
with the same fixture and debug profile:

| Run | plain mean ms | inst mean ms | Δ mean ms | mean % | median % | min ms (plain/inst) | max ms (plain/inst) | meets_target |
|---|---|---|---|---|---|---|---|---|
| final 31-1 | 24.749 | 24.810 | 0.061 | 0.246 | 0.379 | 24.205 / 24.401 | 26.561 / 25.454 | true |
| final 31-2 | 24.443 | 24.472 | 0.029 | 0.120 | 0.368 | 24.230 / 24.339 | 25.224 / 25.317 | true |
| final 31-3 | 24.465 | 24.570 | 0.105 | 0.427 | 0.424 | 24.087 / 24.192 | 25.754 / 25.585 | true |

Final smaller-iteration runs (`bench-final-15iter.txt`, `bench-final-7iter.txt`):

| Run | plain mean ms | inst mean ms | Δ mean ms | mean % | median % | min ms (plain/inst) | max ms (plain/inst) | meets_target |
|---|---|---|---|---|---|---|---|---|
| final 15 | 24.275 | 24.529 | 0.254 | 1.048 | 0.466 | 24.009 / 24.191 | 25.048 / 25.341 | false (mean) |
| final 7 | 24.912 | 25.043 | 0.131 | 0.525 | 0.690 | 24.726 / 24.757 | 25.085 / 25.259 | true |

Verbose final 31-iteration run 1 output (`bench-final-31iter-run1.txt`):

```text
$ tools/cap.sh --timeout 900 5G -- target/debug/tekmerion bench --iterations 31 --format json --state-dir <tmp>
cap.sh: preflight memory available_gb=18 requested_cap_kb=5242880 required_available_kb=15728640 safety_factor=3 verdict=allow override=0
{"fixture":"/mnt/1tb_kingston/Tekmerion/tests/fixtures/native/sub_add_64.cert","fixture_bytes":231932,"fixture_sha256":"cd107618ddc32644c074f23ed7cfd1d0eba28ef2c348a45f63ca5519cad136c5","instrumentation":"execution-event construction + canonical NDJSON encode + append to events.ndjson + /proc/self/status VmRSS/VmHWM/VmSize sampling capped at 10 Hz per stage","instrumented":{"max_ms":25.454,"mean_ms":24.81,"median_ms":24.731,"min_ms":24.401},"iterations":31,"meets_target":true,"note":"measured wall-clock overhead on this host; single-threaded, one process; no numbers are estimated","overhead_mean_percent":0.246,"overhead_median_percent":0.379,"schema":"tekmerion.benchmark/1","target_percent":1,"uninstrumented":{"max_ms":26.561,"mean_ms":24.749,"median_ms":24.638,"min_ms":24.205},"workload":"refcheck::diagnose over the committed sub_add_64 certificate (9 native stages, CNF/encoding/LRAT replay)"}
cap.sh: group=1796588 rc=0 sampled_group_peak_rss_kb=13400 max_process_vmhwm_kb=13540 elapsed_s=1.685
```

Final 15-iteration run mean exceeded 1% solely because of a single instrumented tail sample
(max 25.341 ms while median was 24.273 ms; plain max 25.048 ms): its median overhead was
**0.466%** and `meets_target=false` is reported honestly from the mean rule.

### 3.3 All post-change runs are reported (no cherry-picking)

Additional post-change runs saved in the measurements directory (same code path; earlier
runs before the benchmark alternation change are included):

| File | iterations | mean % | median % | meets_target |
|---|---|---|---|---|
| `bench-after-15iter-5g.txt` (pre-alternation) | 15 | 0.585 | 0.409 | true |
| `bench-after-31iter-run1.txt` (pre-alternation) | 31 | 1.482 | 1.480 | false |
| `bench-after-31iter-run2.txt` (pre-alternation) | 31 | 0.368 | 0.670 | true |
| `bench-after-alt-31iter-run1.txt` | 31 | 0.548 | 0.484 | true |
| `bench-after-alt-31iter-run2.txt` | 31 | 0.566 | 0.547 | true |
| `bench-after-alt-31iter-run3.txt` | 31 | 0.723 | 0.564 | true |
| `bench-after-alt-31iter-run4.txt` | 31 | 0.328 | 0.323 | true |
| `bench-after-alt-31iter-run5.txt` | 31 | 0.373 | 0.219 | true |
| `bench-after-alt-31iter-run6.txt` | 31 | 2.796 | 0.826 | false |
| `bench-after-alt-31iter-run7.txt` | 31 | 0.631 | 0.773 | true |
| `bench-after-alt-15iter.txt` | 15 | 0.953 | 0.918 | true |
| `bench-after-alt-7iter.txt` | 7 | 0.353 | 0.373 | true |
| `bench-final-31iter-run1.txt` | 31 | 0.246 | 0.379 | true |
| `bench-final-31iter-run2.txt` | 31 | 0.120 | 0.368 | true |
| `bench-final-31iter-run3.txt` | 31 | 0.427 | 0.424 | true |
| `bench-final-15iter.txt` | 15 | 1.048 | 0.466 | false (mean) |
| `bench-final-7iter.txt` | 7 | 0.525 | 0.690 | true |

The two post-change mean outliers are host-timing events, not encoder cost: the 2.796% run
has max_ms 44.195 (instrumented) / 41.911 (plain) vs min ~23.9–24.0 ms on a shared host
(load average ~2–3, 3492 threads), inflating one half more than the other; the 1.048% run
has a single 25.341 ms instrumented sample while its median overhead is 0.466%. The
pre-alternation 1.482% run was measured before the warm-up/alternation methodology fix.
Absolute mean overhead on final 31-iteration runs is **0.029–0.105 ms** per run
(~0.12–0.43% of ~24.5 ms), down from **0.353 ms** (~1.44%) before the encoder change.

**Target conclusion:** on the final binary and the committed 31-iteration protocol,
`meets_target=true` on 3/3 runs with mean overhead **0.120–0.427%** and median **0.368–0.424%**
(also true on the final 7-iteration run at 0.525%), so the `<1%` mean target is met on the
debug profile and `tests/fixtures/native/sub_add_64.cert`. It is not universal under host
timing noise: one final 15-iteration run reported mean 1.048% (median 0.466%) and one
earlier run reported 2.796% during a host stall; those runs are reported verbatim. The
release profile remains unmeasured (LLVM OOM limitation), and no claim is made for it.

## 4. Tests and checks (actual output)

Required integration suites (`tests-required.txt`; command and result lines):

```text
$ tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_INCREMENTAL=0 cargo test -j1 --offline --test t11_130_13_overhead_target --test t11_130_observability --test t11_133_10_cli_quality --test t11_134_12_agent_usability --test t11_134_8_hardening_schema_lifecycle
t11_130_13_overhead_target: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
t11_130_observability: test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.11s
t11_133_10_cli_quality: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.62s
t11_134_12_agent_usability: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.16s
t11_134_8_hardening_schema_lifecycle: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.64s
```

Total: **30 passed, 0 failed** across the 5 required suites, including the new
`tests/t11_130_13_overhead_target.rs` (3 passed) and the `t11_133_10_cli_quality`
first-feedback/overhead scorecard test (6 passed).

Unit tests for the touched modules (`tests-unit-encoder.txt`):

```text
$ tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_INCREMENTAL=0 cargo test -j1 --offline --lib -- tools::execution_event::tests tools::json::tests tools::proc::tests
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The new unit tests include `direct_ndjson_writer_is_byte_identical_to_json_tree`,
`direct_ndjson_writer_validates_against_schema_for_representative_events` and
`direct_ndjson_writer_reuses_buffer_capacity` (21 tests matched: 7 execution_event,
10 json, 4 proc; 1317 filtered out).

Schema conformance (`schema-conformance.json`, `schema-conformance.stderr.txt`):

```text
$ target/debug/schema_conformance --root . --json
{"additive_changes":0,"baseline_path":"./tests/t11_134_8_support/schema_baseline.json","breaking_changes":0,"errors":[],"evolution":[],"ok":true,"schema":"tekmerion.schema-conformance/1","schema_count":50,...}
```

`rc=0`, `ok:true`, `breaking_changes:0`, `additive_changes:0`, 50 schemas; baseline unchanged.

Port inventory (`port-inventory-check.txt`):

```text
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516324 markdown_bytes=50998
```

`rc=0`.

Repository invariants:
- `git status --porcelain -- '*.py'` is empty (`python-files-status.txt`, 0 bytes).
- `research/axis-a/proof-consultations.jsonl` is 0 lines (`proof-consultations-lines.txt`).
- Blob sizes (`blob-sizes.txt`): largest changed/added source or test file is
  `src/tools/execution_event.rs` at 90,432 bytes; largest measurement file is
  `tests-required.txt` at 57,853 bytes; all are far below 8,388,608 bytes.
- Receipt lint (`receipt-lint-before.txt` and `receipt-lint-after.txt`):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 13 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 5. Blockers / limitations

- Debug target profile only; release profile not built (T11.133.10 LLVM OOM under 8G; 8G
  cap was refused by the 3× preflight on this host during this task). Release overhead is
  not claimed.
- Host timing noise: 3 of 17 listed post-change runs exceeded 1% mean (1.482% before the
  benchmark alternation fix, 2.796% during a host stall, and 1.048% on a 15-iteration run
  with median 0.466%); the final 31-iteration runs met the target 3/3. All runs are
  included, not selected.
- `tekmerion bench` still uses the short committed valid fixture (`sub_add_64.cert`,
  ~24.5 ms per run debug); no larger valid committed `refcheck` fixture was added, and
  `research/fixtures/native-arith/montmul_n4.cert` is not accepted by `refcheck`.
- Builds at 5G hit `RLIMIT_AS` in the rlib archive step; 6G was needed when the 3×
  preflight permitted it. This is a host resource limitation, not a code defect.
