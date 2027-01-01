# Lifecycle performance receipt

Task `T11.116.15` / receipt `XCII.739`. Generated deterministically by `tools/lifecycle_perf_receipt.py` from committed repository files only; no timestamps and no hand-entered measurement values.

Combines the reusable XCII.721 sealed-check profile with two measured standalone-tool lifecycle probe runs on committed fixtures. All ten lifecycle stages are emitted per run with explicit `measured`, `partial`, `not_applicable` or `unmeasured` status; missing values are `N/A` (not applicable) or `unmeasured`, never guessed. No HOL/kernel, coverage, reserve or soundness claim is made.

## Lifecycle stages

- `environment_init` — Process/tool environment start, argument and measurement setup, helper/runtime initialization before input work.
- `input_validation` — Raw input loading and canonical framing/schema checks before decoding forms.
- `decode` — Canonical input grammar decode into forms/matrix/system structures.
- `semantics_normalise` — Canonical semantic rebuild/normalisation (matrix construction, atom universe and columns).
- `relationships_construct_canonicalise` — Relationship graph/block/candidate-row construction and canonical ordering.
- `certificate_eliminate_reconstruct` — Exact elimination / certificate vector extraction and scaling.
- `obstruction_discovery_search` — Obstruction-directed candidate search / relationship discovery.
- `proof_emit` — Canonical certificate/proof artefact emission and digest.
- `kernel_init_adjudicate` — Adjudication/independent exact verification of the emitted artefact (not a HOL kernel claim).
- `evidence_serialise_replay` — Evidence/certificate serialisation, write/read replay and digest checks.

## Tool availability (honestly probed at capture time)

| tool | available | probe | detail |
|---|---|---|---|
| `perf` | no | shutil.which("perf") | absent: perf binary not found on PATH; no hardware/PMU cache-miss counters available |
| `flamegraph` | no | shutil.which('flamegraph.pl') + common install paths | absent: flamegraph.pl not found; no flamegraph artefact produced |
| `dhat` | no | shutil.which('dhat') + Cargo.toml dependency scan | absent: no dhat binary on PATH and no dhat dependency in Cargo.toml |
| `heaptrack` | no | shutil.which("heaptrack") | absent: heaptrack binary not found on PATH; no heaptrack allocation profile available |
| `valgrind_cachegrind` | no | valgrind --tool=cachegrind --cachegrind-out-file=/dev/null /bin/true (under tools/cap.sh) | valgrind-3.24.0: probe failed rc=132 (==18361== valgrind: Unrecognised instruction at address 0x4029f0d.); no cache-miss metric claimed |
| `criterion` | no | shutil.which('criterion') + Cargo.toml dependency scan | absent: no criterion binary on PATH and no criterion dependency in Cargo.toml |
| `tracing` | no | shutil.which('tracing') + Cargo.toml dependency scan | absent: no tracing binary on PATH and no tracing dependency in Cargo.toml; probe uses std::time/Instant and /proc measurement |
| `rustc` | yes | rustc --version | rustc 1.98.0 (88d9e12ae 2026-08-18) |
| `cap_sh` | yes | filesystem check tools/cap.sh | tools/cap.sh present |

## Provenance

| path | role | bytes | sha256 |
|---|---|---:|---|
| `TODO.md` | task-queue | 100000 | `f6cb8d8dd27b7a567531a61d8152293a259c34a78acb56d57600bb33cc75e3ba` |
| `research/axis-a/lifecycle-perf-receipt.schema.json` | receipt-schema | 10018 | `000eeb1eb6985d12c0fb6583c1c776c0c8599aa5d4b28d08b9810a53509c4716` |
| `research/axis-a/marginal-cost.json` | marginal-cost-report | 543553 | `77d64e037272a33ce863958d495004c42eb5eaf77794fe6d7bea17e44c78e425` |
| `research/axis-a/proof-consultations.jsonl` | proof-exposure-log | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates` | probe-input-fixture | 286 | `4a98a7707278dd35d402fccc222d656dec35bb76f13ab524367797bfd444eb84` |
| `research/fixtures/incremental-dsfb/fold4_missing_terminal.system` | probe-input-fixture | 1923 | `366056b2d3b253d9be9c4d1b4e6b94af47bb601a4e39e7010b44c691d6e93768` |
| `research/fixtures/sparse-linear/fold4.system` | probe-input-fixture | 1985 | `86df236d691b6d436aefd79af66742a185abedfe6a96a0ecf13babd0cc1636e3` |
| `research/receipts/xcii721-sealed-check-profile.json` | reused-profile-json | 64380 | `b6e47abe4a6e5ef15eaf0a83e199ad254ad476ca5b0df640c8679bd4c3637070` |
| `research/receipts/xcii721-sealed-check-profiling.md` | reused-profile-receipt | 23454 | `1d0e35b110b4eff62c987ef683a0768dae040ff38930eb62d9e1f1a93064376b` |
| `research/receipts/xcii739-lifecycle-perf-capture.json` | probe-capture | 45790 | `08bb2e71d94b1754fc12948c9291ea5f62335e97f367f3d5335afc9b54f5daa0` |
| `research/todo-archive/T11.116.md` | task-queue-archive | 47675 | `505a65c67c8776e6c0eccb5636d78dea104f2c427f2557b008db79dea31d37d9` |
| `src/tools/arith_derive/exact_int.rs` | instrumentation-source | 16129 | `c629d34c25df6d365a36acb39ca8847f1b112149b9226c03dda30520c81f873e` |
| `src/tools/arith_derive/linear_certificate.rs` | instrumentation-source | 111619 | `f52c40a8f434c95c6dbc0cb4edd78129197d6718b78cf8c8f57866d31cfa6e0f` |
| `tools/incremental_dsfb.rs` | instrumentation-source | 196693 | `0a3dd5c510c882e4868a4a04fe2dbadbe5100ac35518a48bcd83521be081c884` |
| `tools/lifecycle_perf_probe.rs` | instrumentation-source | 50746 | `cbe56e91eaa95000563a8f984b94acb5f0dcfe2aefc966f92b962c739a71fbe5` |
| `tools/native_arith_check.rs` | instrumentation-source | 36964 | `b5e8bf77ee295706dfceb859a30d8bef08909f3ea6ee1499a7fee562307562fe` |
| `tools/sparse_linear_cert.rs` | instrumentation-source | 137287 | `ba6cd136876d2f86ccff1698c0cc5702fb3f2a72fe750ebdd80ea8b53f847d54` |

## Run `xcii721_sealed_check_profile_reuse`

- kind: `reused_committed_profile`
- tool: tools/profile_sealed_check.py (XCII.721 committed profile reused read-only)
- description: Reused committed XCII.721 sealed-check profile buckets and cap summaries; no new HOL/kernel run was executed for this receipt.

| input | bytes | sha256 |
|---|---:|---|
| `research/receipts/xcii721-sealed-check-profile.json` | 64380 | `b6e47abe4a6e5ef15eaf0a83e199ad254ad476ca5b0df640c8679bd4c3637070` |
| `research/receipts/xcii721-sealed-check-profiling.md` | 23454 | `1d0e35b110b4eff62c987ef683a0768dae040ff38930eb62d9e1f1a93064376b` |

Resource (`measured`): source `research/receipts/xcii721-sealed-check-profiling.md#outer-cap-summary; research/receipts/xcii721-sealed-check-profile.json#cap_summaries`

| stage | status | wall_s | cpu_user_s | cpu_sys_s | peak_rss_kb | rss_kb | allocations | alloc_bytes | method / reason |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `environment_init` | partial | 639.579774 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 timed bucket environment_startup_and_helper_loading (environment/helper loading before proof work); sum of one measured bucket |
| `input_validation` | partial | 0.12733674 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 shells validation/guard/manifest pre-kernel bucket sum (derived from measured buckets, rounded 9 decimals) |
| `decode` | partial | 1.675103 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 ELF define + ARM instruction decode buckets (derived sum) |
| `semantics_normalise` | partial | 1.70884323 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 HOL validation goal setup + digitize buckets (derived sum) |
| `relationships_construct_canonicalise` | not_applicable | N/A | N/A | N/A | N/A | N/A | N/A | N/A | not applicable; reason: reused XCII.721 sealed-check proof profile does not construct/canonicalise a relationship system |
| `certificate_eliminate_reconstruct` | not_applicable | N/A | N/A | N/A | N/A | N/A | N/A | N/A | not applicable; reason: reused XCII.721 sealed-check proof profile is not a sparse linear certificate solve; no certificate elimination/reconstruction stage is present |
| `obstruction_discovery_search` | not_applicable | N/A | N/A | N/A | N/A | N/A | N/A | N/A | not applicable; reason: reused XCII.721 sealed-check proof profile performs no obstruction/candidate discovery search |
| `proof_emit` | partial | 14.7798102 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 sealed helper compile/link + timed tactic proof construction buckets (derived sum, rounded 9 decimals; hol_tactic_total includes its sub-buckets and this stage is not summed with them elsewhere) |
| `kernel_init_adjudicate` | partial | 0.01617384 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 kernel final residual verdict serialization bucket; full kernel proof checking is inside hol_tactic_total/environment spans; external adjudicator replay is counted under evidence_serialise_replay |
| `evidence_serialise_replay` | partial | 0.043410301 | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | unmeasured | reused XCII.721 transcript echo, post-kernel manifest binding, post-kernel shell and adjudicator replay buckets (derived sum) |

| metric | value | unit | status | method / reason |
|---|---:|---|---|---|
| `kernel_peak_rss_kb` | 360164 | KiB | measured | XCII.721 capped kernel process VmHWM |
| `kernel_cap_elapsed_s` | 654.413 | seconds | measured | XCII.721 capped kernel process elapsed wall |
| `compile_peak_rss_kb` | 65472 | KiB | measured | XCII.721 capped compile process VmHWM |
| `outer_cap_elapsed_s` | 656.391 | seconds | measured | XCII.721 outer capped wrapper elapsed wall from receipt verbatim |
| `outer_peak_rss_kb_max_process_vmhwm` | 41848 | KiB | measured | XCII.721 outer capped wrapper max_process_vmhwm_kb from receipt verbatim |
| `outer_peak_rss_kb_sampled_group` | 71876 | KiB | measured | XCII.721 outer capped wrapper sampled_group_peak_rss_kb from receipt verbatim |
| `hol_gc_minor_words_delta` | 2896913521 | words | measured | XCII.721 last_minor_words - first_minor_words |
| `hol_gc_major_words_delta` | 59541377 | words | measured | XCII.721 last_major_words - first_major_words |
| `hol_gc_probe_count` | 173 | probes | measured | XCII.721 GC probe samples |
| `hol_peak_heap_words` | 40627711 | words | measured | XCII.721 peak heap words |
| `hol_peak_top_heap_words` | 44330491 | words | measured | XCII.721 peak top heap words |
| `cpu_time_sum_user_s` | 2.847261 | seconds | measured | XCII.721 sum of timed tactic line user CPU |
| `cpu_time_max_user_s` | 0.034012 | seconds | measured | XCII.721 max timed tactic line user CPU |
| `cpu_time_simulation_sum_user_s` | 2.811971 | seconds | measured | XCII.721 sum of simulation line user CPU |
| `cpu_time_line_count` | 327 | lines | measured | XCII.721 timed tactic CPU line count |
| `cache_misses` | unmeasured | events | unmeasured | XCII.721 profile has no cache-miss counter; reason: no cache-miss instrumentation in XCII.721; perf/cachegrind unavailable or failed on capture host |

- note: Stage wall components are non-additive spans across process boundaries; no total-speedup or budget claim is derived.
- note: Per-stage CPU/RSS/allocation fields are explicitly unmeasured for this reused profile; only wall bucket sums are derived.
- note: hol_gc_* word counts are an allocation proxy recorded by the XCII.721 GC probes, not per-stage allocator counts.

## Run `fold4_sparse_linear_cert`

- kind: `measured_probe_run`
- tool: tools/lifecycle_perf_probe.rs + tools/sparse_linear_cert.rs
- description: sparse_linear_cert adaptive exact solve on committed fold4.system
- command: `tools/cap.sh --timeout 120 2G -- .bench/t11_139_lpr_capture/lifecycle_perf_probe sparse research/fixtures/sparse-linear/fold4.system --cert-out .bench/t11_139_lpr_capture/fold4.cert`
- returncode: `0`

| input | bytes | sha256 |
|---|---:|---|
| `research/fixtures/sparse-linear/fold4.system` | 1985 | `86df236d691b6d436aefd79af66742a185abedfe6a96a0ecf13babd0cc1636e3` |

Resource (`measured`): source `research/receipts/xcii739-lifecycle-perf-capture.json#runs[0].probe.resource`; wall_s=0.001304894, cpu_user_s=0.001664, cpu_sys_s=0.000603, peak_rss_kb=3556

| stage | status | wall_s | cpu_user_s | cpu_sys_s | peak_rss_kb | rss_kb | allocations | alloc_bytes | method / reason |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `environment_init` | measured | 1.914e-06 | 3e-06 | 0 | 3096 | 3100 | 11 | 567 | probe process entry through argument parsing and measurement setup (std runtime, no external profiler attached) |
| `input_validation` | measured | 3.6558e-05 | 3.6e-05 | 0 | 3176 | 3176 | 67 | 19918 | probe raw LF/header/claim/dims/target/fact framing validation + file read + SHA-256 (tools/lifecycle_perf_probe.rs) |
| `decode` | measured | 0.000161441 | 0.000162 | 0 | 3388 | 3388 | 6213 | 210457 | tools/sparse_linear_cert.rs parse_system (canonical grammar/dims/forms parser) |
| `semantics_normalise` | measured | 0.000239757 | 0.000239 | 0 | 3436 | 3436 | 6597 | 308017 | probe canonical System::from_parts rebuild and matrix/atom equality check |
| `relationships_construct_canonicalise` | measured | 2.2482e-05 | 2.3e-05 | 0 | 3444 | 3444 | 242 | 40337 | tools/sparse_linear_cert.rs connected_blocks_pub + submatrix_pub canonical block decomposition |
| `certificate_eliminate_reconstruct` | measured | 0.000229168 | 0.000229 | 0 | 3488 | 3488 | 6082 | 305658 | tools/sparse_linear_cert.rs solve_system(Algorithm::Auto) exact adaptive sparse elimination + scaling |
| `obstruction_discovery_search` | not_applicable | N/A | N/A | N/A | N/A | N/A | N/A | N/A | not applicable; reason: sparse_linear_cert solves a supplied canonical system; no obstruction/candidate discovery search is performed (see incremental_dsfb run for that stage) |
| `proof_emit` | measured | 4.7339e-05 | 0 | 4.7e-05 | 3504 | 3504 | 1267 | 71324 | tools/sparse_linear_cert.rs certificate_text canonical payload + SHA-256 digest emission |
| `kernel_init_adjudicate` | measured | 0.000259454 | 0 | 0.00026 | 3556 | 3556 | 10861 | 406814 | tools/sparse_linear_cert.rs verify_certificate_text independent exact rational replay (isolated verifier, not HOL kernel) |
| `evidence_serialise_replay` | measured | 0.000217185 | 0 | 0.000217 | 3556 | 3556 | 8869 | 280802 | probe certificate write + read-back + canonical parse_certificate digest replay |

| metric | value | unit | status | method / reason |
|---|---:|---|---|---|
| `input_file_bytes` | 1985 | bytes | measured | probe file read |
| `input_file_sha256` | 86df236d691b6d436aefd79af66742a185abedfe6a96a0ecf13babd0cc1636e3 | sha256 | measured | probe SHA-256 of input bytes |
| `decoded_facts` | 11 | facts | measured | parse_system |
| `decoded_atoms` | 26 | atoms | measured | parse_system |
| `input_coefficient_bit_length_max` | 513 | bits | measured | max exact bit length over parsed target/fact rational numerators and denominators |
| `matrix_rows` | 26 | rows | measured | canonical MatrixSystem rows |
| `matrix_cols` | 11 | cols | measured | canonical MatrixSystem cols (facts) |
| `matrix_nnz` | 43 | nonzeros | measured | MatrixSystem::nnz |
| `matrix_density` | 0.15034965 | fraction_of_entries | measured | matrix_nnz / (matrix_rows * matrix_cols), exact integer counts |
| `blocks` | 1 | blocks | measured | connected_blocks_pub |
| `max_block_rows` | 26 | rows | measured | connected_blocks_pub |
| `max_block_cols` | 11 | cols | measured | connected_blocks_pub |
| `solver` | auto:markowitz | name | measured | SolveStats.solver |
| `solver_fallback_used` | false | bool | measured | SolveStats.fallback_used |
| `solve_blocks` | 1 | blocks | measured | SolveStats.blocks |
| `solve_rows` | 26 | rows | measured | SolveStats.rows |
| `solve_cols` | 11 | cols | measured | SolveStats.cols |
| `solve_nnz_initial` | 43 | nonzeros | measured | SolveStats.nnz_initial |
| `eliminations` | 0 | operations | measured | SolveStats.eliminations |
| `fill_ins` | 0 | entries | measured | SolveStats.fill_ins |
| `fill_in_per_initial_nnz` | 0 | ratio | measured | fill_ins / nnz_initial from SolveStats |
| `pivots` | 11 | pivots | measured | SolveStats.pivots |
| `primes_used` | 0 | primes | measured | SolveStats.primes_used |
| `reconstruction_attempts` | 0 | attempts | measured | SolveStats.reconstruction_attempts |
| `exact_verification_passes` | 1 | passes | measured | SolveStats.exact_verification_passes |
| `markowitz_estimate` | 0 | work_estimate | measured | SolveStats.markowitz_estimate |
| `solution_nonzero_coeffs` | 11 | coefficients | measured | ScaledSolution.nonzero_coeffs |
| `certificate_scale_bit_length` | 1 | bits | measured | ExactInt::to_string exact bit length |
| `certificate_coefficient_bit_length_max` | 449 | bits | measured | exact bit length of nonzero emitted certificate coefficients |
| `certificate_coefficient_bit_length_min` | 1 | bits | measured | exact bit length of nonzero emitted certificate coefficients |
| `certificate_nonzero_coeffs` | 11 | coefficients | measured | nonzero emitted certificate coefficients |
| `certificate_bytes` | 2843 | bytes | measured | certificate_text length |
| `certificate_sha256` | fa884e4c51401a9ae3def62a97c999e9f24a0aa43b3d3b51d5072fb029d8dc29 | sha256 | measured | SHA-256 of full emitted certificate text |
| `certificate_verified` | true | bool | measured | verify_certificate_text returned Ok |
| `certificate_digest` | 7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9 | sha256 | measured | Verified.digest |
| `certificate_payload_bytes` | 2764 | bytes | measured | Verified.payload_bytes |
| `certificate_verified_facts` | 11 | facts | measured | Verified.facts |
| `certificate_verified_atoms` | 26 | atoms | measured | Verified.atoms |
| `certificate_residual_rows` | 26 | rows | measured | Verified.residual_rows |
| `certificate_verified_nonzero_coeffs` | 11 | coefficients | measured | Verified.nonzero_coeffs |
| `evidence_replay_bytes` | 2843 | bytes | measured | replayed certificate bytes |
| `evidence_replay_ok` | true | bool | measured | byte equality + canonical parse digest replay |
| `cache_misses` | unmeasured | events | unmeasured | none (perf/cachegrind unavailable on host; see capture tool_availability); reason: cache-miss counters require perf or cachegrind, neither runs on this host; no cache-miss value is claimed |

- note: Stage wall time from Instant; CPU split from getrusage(RUSAGE_SELF); peak_rss_kb is process VmHWM at stage end (monotonic), rss_kb is current VmRSS.
- note: Allocation counts/bytes are counting-global-allocator deltas for the probe process including included tool modules.
- note: Cache misses are explicitly unmeasured; perf/cachegrind unavailable or failed on capture host.
- note: Isolated standalone-tool run on a committed logical fixture; not HOL Light/kernel timing and not a coverage/reserve/soundness claim.

## Run `fold4_missing_terminal_incremental_dsfb`

- kind: `measured_probe_run`
- tool: tools/lifecycle_perf_probe.rs + tools/incremental_dsfb.rs
- description: incremental_dsfb obstruction-directed search and certificate extraction on committed fold4_missing_terminal fixture
- command: `tools/cap.sh --timeout 120 2G -- .bench/t11_139_lpr_capture/lifecycle_perf_probe incremental research/fixtures/incremental-dsfb/fold4_missing_terminal.system research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates --cert-out .bench/t11_139_lpr_capture/fold4_missing_terminal.cert --evidence-out .bench/t11_139_lpr_capture/fold4_missing_terminal.evidence.json`
- returncode: `0`

| input | bytes | sha256 |
|---|---:|---|
| `research/fixtures/incremental-dsfb/fold4_missing_terminal.system` | 1923 | `366056b2d3b253d9be9c4d1b4e6b94af47bb601a4e39e7010b44c691d6e93768` |
| `research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates` | 286 | `4a98a7707278dd35d402fccc222d656dec35bb76f13ab524367797bfd444eb84` |

Resource (`measured`): source `research/receipts/xcii739-lifecycle-perf-capture.json#runs[1].probe.resource`; wall_s=0.004922074, cpu_user_s=0.001224, cpu_sys_s=0.001643, peak_rss_kb=3488

| stage | status | wall_s | cpu_user_s | cpu_sys_s | peak_rss_kb | rss_kb | allocations | alloc_bytes | method / reason |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `environment_init` | measured | 3.656e-06 | 0 | 5e-06 | 3028 | 3028 | 16 | 1071 | probe process entry through argument parsing and measurement setup (std runtime, no external profiler attached) |
| `input_validation` | measured | 0.003142413 | 0 | 5.5e-05 | 3164 | 3164 | 61 | 21248 | probe raw LF/header/claim/dims/target/fact and candidate framing validation + file reads + SHA-256 (tools/lifecycle_perf_probe.rs) |
| `decode` | measured | 0.000146023 | 0 | 0.000146 | 3260 | 3260 | 5910 | 168086 | tools/incremental_dsfb.rs parse_system + parse_candidates canonical grammar parsers |
| `semantics_normalise` | measured | 1.628e-05 | 0 | 1.6e-05 | 3268 | 3268 | 94 | 14432 | tools/incremental_dsfb.rs Universe::build canonical atom universe and column index |
| `relationships_construct_canonicalise` | measured | 0.00021945 | 0 | 0.000219 | 3288 | 3292 | 6106 | 259814 | tools/incremental_dsfb.rs Universe::row_of_form for target/base/candidate relationship rows |
| `certificate_eliminate_reconstruct` | not_applicable | N/A | N/A | N/A | N/A | N/A | N/A | N/A | not applicable; reason: the incremental engine extracts the final certificate inside obstruction_discovery_search; independent elimination metrics are measured in the sparse_linear_cert fold4 run |
| `obstruction_discovery_search` | measured | 0.00075053 | 0.000747 | 0 | 3488 | 3488 | 19252 | 654798 | tools/incremental_dsfb.rs run_with_mode(incremental, Schedule::Cost) obstruction-directed candidate search, basis updates, certificate extraction and exact verification |
| `proof_emit` | measured | 5.879e-05 | 5.9e-05 | 0 | 3488 | 3488 | 1287 | 84726 | tools/incremental_dsfb.rs certificate_text canonical payload reconstruction checked byte-equal to produced certificate |
| `kernel_init_adjudicate` | measured | 0.000417419 | 0.000418 | 0 | 3488 | 3488 | 16548 | 368233 | tools/native_arith_check.rs verify_text independent exact identity/digest replay (isolated verifier, not HOL kernel) |
| `evidence_serialise_replay` | measured | 8.2704e-05 | 0 | 8.1e-05 | 3488 | 3488 | 378 | 68624 | tools/incremental_dsfb.rs run_json evidence + certificate write/read-back byte and SHA-256 replay (not a re-solve) |

| metric | value | unit | status | method / reason |
|---|---:|---|---|---|
| `system_file_bytes` | 1923 | bytes | measured | probe file read |
| `system_file_sha256` | 366056b2d3b253d9be9c4d1b4e6b94af47bb601a4e39e7010b44c691d6e93768 | sha256 | measured | probe SHA-256 of system bytes |
| `candidates_file_bytes` | 286 | bytes | measured | probe file read |
| `candidates_file_sha256` | 4a98a7707278dd35d402fccc222d656dec35bb76f13ab524367797bfd444eb84 | sha256 | measured | probe SHA-256 of candidates bytes |
| `decoded_base_facts` | 10 | facts | measured | ParsedBase.facts |
| `decoded_candidates` | 4 | candidates | measured | parse_candidates |
| `universe_atoms` | 26 | atoms | measured | Universe.atoms |
| `universe_cols` | 26 | cols | measured | Universe.cols |
| `universe_has_constant_column` | false | bool | measured | Universe.include_constant |
| `target_row_nnz` | 13 | nonzeros | measured | Universe::row_of_form |
| `base_relationship_row_nnz` | 39 | nonzeros | measured | sum of Universe::row_of_form nonzeros over base facts |
| `candidate_relationship_row_nnz` | 9 | nonzeros | measured | sum of Universe::row_of_form nonzeros over candidate rows |
| `input_coefficient_bit_length_max` | 513 | bits | measured | max exact bit length over parsed base+candidate rational numerators and denominators |
| `candidates_accepted` | 1 | candidates | measured | RunResult.accepted |
| `candidates_rejected_irrelevant` | 3 | candidates | measured | RunResult.rejected_irrelevant |
| `discovery_steps` | 1 | steps | measured | RunResult.steps |
| `final_rank` | 11 | rank | measured | RunResult.final_rank |
| `final_nullspace_dim` | 15 | dimension | measured | RunResult.final_nullspace_dim |
| `witness_checks` | 1 | checks | measured | RunResult.witness_checked |
| `ops_total_terms` | 220 | terms | measured | Ops::total_terms |
| `ops_row_reductions` | 11 | operations | measured | Ops.row_reductions |
| `ops_row_reduce_terms` | 36 | terms | measured | Ops.reduce_terms |
| `ops_basis_updates` | 3 | operations | measured | Ops.basis_updates |
| `ops_nullspace_updates` | 47 | operations | measured | Ops.nullspace_updates |
| `ops_exact_verifications` | 1 | operations | measured | Ops.exact_verifications |
| `ops_full_recomputes` | 0 | operations | measured | Ops.full_recomputes |
| `certificate_nonzero_coeffs` | 11 | coefficients | measured | CertificateResult.nonzero_coeffs |
| `certificate_coefficient_bit_length_max` | 449 | bits | measured | exact bit length of nonzero emitted certificate coefficients |
| `certificate_coefficient_bit_length_min` | 1 | bits | measured | exact bit length of nonzero emitted certificate coefficients |
| `certificate_scale_bit_length` | 1 | bits | measured | ExactInt canonical decimal exact bit length |
| `certificate_nonzero_coeffs_from_scan` | 11 | coefficients | measured | nonzero emitted certificate coefficients |
| `certificate_bytes` | 2843 | bytes | measured | certificate text length |
| `certificate_payload_bytes` | 2764 | bytes | measured | CertificateResult.payload_bytes |
| `certificate_digest` | 7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9 | sha256 | measured | CertificateResult.digest |
| `certificate_sha256` | fa884e4c51401a9ae3def62a97c999e9f24a0aa43b3d3b51d5072fb029d8dc29 | sha256 | measured | SHA-256 of full emitted certificate text |
| `certificate_forms_terms_checked` | 38 | terms | measured | CertificateResult.forms_terms_checked |
| `certificate_residual_rows` | 26 | rows | measured | CertificateResult.residual_rows |
| `certificate_verified` | true | bool | measured | native_check::verify_text returned Ok |
| `independent_verifier_digest_match` | true | bool | measured | native_arith_check digest equals emitted certificate digest |
| `independent_verifier_scale` | 1 | integer | measured | native_check::Verified.scale |
| `independent_verifier_facts` | 11 | facts | measured | native_check::Verified.facts |
| `independent_verifier_atoms` | 26 | atoms | measured | native_check::Verified.atoms |
| `independent_verifier_payload_bytes` | 2764 | bytes | measured | native_check::Verified.payload_bytes |
| `evidence_json_bytes` | 2562 | bytes | measured | run_json evidence length |
| `evidence_json_sha256` | 0f8549df177d48335ac94b6718d75a619da2db59de3ee51f56a0cc4a44d2c76a | sha256 | measured | SHA-256 of serialized run_json evidence |
| `evidence_replay_ok` | true | bool | measured | byte equality + SHA-256 replay of written evidence/certificate |
| `cache_misses` | unmeasured | events | unmeasured | none (perf/cachegrind unavailable on host; see capture tool_availability); reason: cache-miss counters require perf or cachegrind, neither runs on this host; no cache-miss value is claimed |

- note: Stage wall time from Instant; CPU split from getrusage(RUSAGE_SELF); peak_rss_kb is process VmHWM at stage end (monotonic), rss_kb is current VmRSS.
- note: Allocation counts/bytes are counting-global-allocator deltas for the probe process including included tool modules.
- note: Cache misses are explicitly unmeasured; perf/cachegrind unavailable or failed on capture host.
- note: Isolated standalone-tool run on a committed logical fixture; not HOL Light/kernel timing and not a coverage/reserve/soundness claim.

## Required metric coverage

| requested metric | status | where | note |
|---|---|---|---|
| `allocation_counts` | measured | `fold4_sparse_linear_cert stages[].allocations/alloc_bytes/deallocations`<br>`fold4_missing_terminal_incremental_dsfb stages[].allocations/alloc_bytes/deallocations`<br>`xcii721_sealed_check_profile_reuse metrics hol_gc_minor_words_delta/hol_gc_major_words_delta` | counting-global-allocator deltas for the probe process in both measured runs; XCII.721 GC word deltas are a committed allocation proxy, not per-stage allocator counts |
| `cache_misses` | unmeasured | — | perf/heaptrack/DHAT/flamegraph absent on the capture host and valgrind Cachegrind fails on the host loader; the per-run cache_misses metric is explicitly unmeasured and no cache-miss value is claimed |
| `coefficient_bit_lengths` | measured | `fold4_sparse_linear_cert metrics input_coefficient_bit_length_max, certificate_coefficient_bit_length_max/min, certificate_scale_bit_length`<br>`fold4_missing_terminal_incremental_dsfb metrics input_coefficient_bit_length_max, certificate_coefficient_bit_length_max/min, certificate_scale_bit_length` | exact bit lengths computed from canonical decimal ExactInt strings (no logarithm approximation) |
| `matrix_density` | measured | `fold4_sparse_linear_cert metrics matrix_rows, matrix_cols, matrix_nnz, matrix_density` | exact integer matrix_nnz / (matrix_rows * matrix_cols) from canonical MatrixSystem |
| `elimination_fill_in` | measured | `fold4_sparse_linear_cert metrics solver, eliminations, fill_ins, fill_in_per_initial_nnz, pivots, primes_used, reconstruction_attempts` | SolveStats from sparse_linear_cert solve_system(Algorithm::Auto); zero fill-in on the committed fold4 fixture is the actual measured value |
| `certificate_sizes` | measured | `fold4_sparse_linear_cert metrics certificate_bytes, certificate_payload_bytes, certificate_digest, certificate_sha256`<br>`fold4_missing_terminal_incremental_dsfb metrics certificate_bytes, certificate_payload_bytes, certificate_digest, certificate_sha256, evidence_json_bytes, evidence_json_sha256` | emitted canonical certificate/evidence byte lengths and SHA-256 digests, with independent verifier replay |

## Integration

- marginal-cost report: `research/axis-a/marginal-cost.json` (schema `tekmerion.marginal-cost/1`, sha256 `77d64e037272a33ce863958d495004c42eb5eaf77794fe6d7bea17e44c78e425`); this receipt carries a parseable session footer for `tools/marginal_cost.py` and is refreshed alongside it.
- proof exposure log: `research/axis-a/proof-consultations.jsonl` (0 lines); no human proof access.
- sealed mode: standalone_tools_only=true; Instrumentation lives under tools/ and research/; it does not load sealed images, read human proof files, weaken sealed mode, or modify src/** or frozen artifacts.

## Limits and honest nulls

- The XCII.721 run reuses committed measurements only; no new HOL Light/kernel run was executed for this receipt and no HOL/kernel speedup is claimed.
- The two probe runs are isolated standalone-tool runs on committed logical fixtures (sub-millisecond to millisecond); they are not kernel, coverage, reserve or end-to-end performance claims.
- Stage wall times use Instant from probe main entry; CPU user/sys come from getrusage(RUSAGE_SELF) (process CPU from exec, which can include loader work before the first marker and may quantize to zero on sub-tick stages). Wall values are not summed into a cross-stage total or speedup claim.
- Peak RSS is per-process VmHWM at stage end (monotonic within the probe process); cap.sh group sampling can report 0 for sub-500ms processes, so probe VmHWM is used for measured-run peak RSS.
- Allocation counts/bytes are process-local counting-global-allocator deltas including included tool modules, not OS page-fault counts or allocator-internal metadata.
- Cache-miss counters are unmeasured: perf/flamegraph/DHAT/heaptrack are absent and valgrind Cachegrind fails on the host loader (SIGILL); no cache-miss value is claimed.
- XCII.721 stage wall components are non-additive spans across process boundaries; component provenance is recorded per stage and no additive total is asserted.
- No file under src/** was modified by the instrumentation; the probe reads committed exact_int.rs/linear_certificate.rs via #[path] only. No human proof file was read; proof exposure log remains 0 lines.
- null: cache_misses: null with status=unmeasured for both probe runs and the reused XCII.721 profile (tools absent or failing on the capture host).
- null: XCII.721 per-stage cpu_user_s, cpu_sys_s, peak_rss_kb, rss_kb, allocations, alloc_bytes and deallocations are null with explicit unmeasured entries; only wall bucket sums are derived.
- null: probe run process cap.sh sampled_group_peak_rss_kb/max_process_vmhwm_kb may be 0 for sub-500ms runs (observed 0 in the committed capture); the probe's own VmHWM is recorded instead and the cap summary is retained verbatim.
- null: No external code or profiler was imported; no flamegraph/DHAT/heaptrack/Criterion/tracing artefact is claimed.
