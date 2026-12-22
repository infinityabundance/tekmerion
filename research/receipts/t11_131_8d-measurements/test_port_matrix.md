# T11.131.8d port matrix

Native test target: `tests/t11_131_8d_python_test_batch.rs` (192 tests).
Counts from `cargo test --offline --test t11_131_8d_python_test_batch -- --list`.

| module (`tests/t11_131_8d_batch/`) | tests | source Python test |
| --- | ---: | --- |
| `bound_observation_fixture.rs` | 7 | `tests/bound_observation_fixture.py` |
| `synthetic_compiler.rs` | 6 | `tests/fixtures/sealed/synthetic_compiler.py` |
| `acceleration_policy.rs` | 13 | `tests/test_acceleration_policy.py` |
| `answer_version.rs` | 21 | `tests/test_answer_version.py` |
| `attempt_budget.rs` | 9 | `tests/test_attempt_budget.py` |
| `bounded_parallel.rs` | 12 | `tests/test_bounded_parallel.py` |
| `bridge_fwd_cert.rs` | 15 | `tests/test_bridge_fwd_cert.py` |
| `cap_rss.rs` | 22 | `tests/test_cap_rss.py` |
| `coverage_frontier.rs` | 18 | `tests/test_coverage_frontier.py` |
| `dependency_closure.rs` | 10 | `tests/test_dependency_closure.py` |
| `dsfb_discovery.rs` | 4 | `tests/test_dsfb_discovery.py` |
| `engine_prediction.rs` | 14 | `tests/test_engine_prediction.py` |
| `evidence_store.rs` | 16 | `tests/test_evidence_store.py` |
| `failed_construction.rs` | 15 | `tests/test_failed_construction_benchmark.py` |
| `hf_direct_sync.rs` | 10 | `tests/test_hf_direct_sync.py` |
| **total** | **192** | **15 Python test files** |

## Parity notes and limits

- `bound_observation_fixture.py` and `synthetic_compiler.py` are fixture builders rather than
  test classes; their behaviour is ported to native Rust helpers plus 7 and 6 bounded tests.
- `bridge_fwd_cert.rs` asserts the current source's `FWD_WC_TEL_2`/`FWD_WC_TEL_3` tokens
  faithfully; T11.134.14's planned token removal will require updating these assertions.
- `coverage_frontier.rs`: the Python audit-hook proof guard cannot exist natively; the port
  verifies the native allowlist and forbidden-marker checks fail closed structurally. Recorded
  as a limitation rather than a byte-for-byte audit-hook port.
- `cap_rss.rs`: cgroup v2 user-scope tests skip with the probe detail when enforcement is
  unavailable; this host's cgroup v2 path executed (the nested outer-sampler test performed
  its allocation assertion). The wrapper copies live in a bounded synthetic repo.
- `dependency_closure.rs`: substitution control uses the native bound-observation fixture and
  removes its `/tmp/tekmerion-substitution-control/<dir>` copy; the real proof tree is never
  opened or unlocked.
- `dsfb_discovery.rs`: compiles committed `tools/incremental_dsfb.rs` and
  `tools/native_arith_check.rs` with `rustc` and replays exact rational certificates natively.
- `evidence_store.rs`: uses installed codec tools and system `libsqlite3`; path-policy tests use
  temporary path segments/absolute temp paths (native `REPO_ROOT` is the manifest dir) and never
  open a real protected proof or answer path. Direct helper assertions mirror the Python test's
  in-process calls.
- `failed_construction.rs`: parse-only/library gate on synthetic FCB logs; no HOL Light or kernel
  build is performed.
- `hf_direct_sync.rs`: local bare git repositories only; no network.
- `bounded_parallel.rs`: compiles `tools/bounded_parallel.rs`; fixing a scheduling flake made the
  reverse-stagger completion hook publish completions deterministically in reverse order and
  removed measured `max_active` values from selftest detail strings. No Python runtime anywhere.
- No test in the batch spawns `python3`/Python; `python_free_scan.txt` has no matches.
