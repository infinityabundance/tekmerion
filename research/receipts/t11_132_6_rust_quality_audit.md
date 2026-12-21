# T11.132.6 — Idiomatic Rust quality audit of ported modules with targeted safe fixes and measurements

- **Task:** T11.132.6 bounded idiomatic-Rust audit of `src/tools/**` and `src/bin/**`, targeted safe fixes, regression tests and measured evidence.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **supersedes:** []
- **superseded_by:** null
- **Language:** Rust only for all committed code, tests and measurement scripts. No `.py` file was created, edited, renamed or deleted. Python was never invoked by this task; all commands were native Rust/cargo/rg/awk/git and shell wrappers.
- **Changes:** left uncommitted in the working tree for orchestrator publication. No commit, push, branch switch or amend was performed.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` remains 0 lines (verified in the final status/check section); `git status --porcelain -- '*.py'` is empty; no proof tree, `.bench/ml_files`, answer text or protected path was opened, listed or modified.
- **Repository state before work** (verbatim output of `sh tools/receipt_state.sh`, stored in `research/receipts/t11_132_6-measurements/receipt_state.txt`):

```text
base=b40f19c15fdf1e6e159e3e41f49179dde6eca61b branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Files changed

- `src/tools/redteam_common.rs` — panic-free handling of an empty argv in `Suite::cli`; removed an avoidable evidence-excerpt clone in `Suite::add_record`.
- `src/tools/sealed_clean_image.rs` — routed `ocamlobjinfo` and `ocamlc -version` through the bounded subprocess helper (`timeout_ms`, process group, bounded output, structured errors); added `ocamlobjinfo_with_timeout`; moved `closure` values into the manifest instead of deep-cloning every parsed `ocamlobjinfo` document.
- `src/tools/postcond.rs` — deterministic ordering of role validation in `ArithmeticExpr::semantic_key` (sorted binding names before empty/duplicate role checks).
- `src/bin/tekmerion.rs` — replaced the panic-capable detach-log clone fallback `unwrap()` with a structured `Internal` error.
- `tests/t11_132_6_rust_quality.rs` — 5 bounded native tests covering every applied fix and the new timeout/process-group cleanup path.
- `research/rust-port-inventory.json`, `research/rust-port-inventory.md` — regenerated with `port_inventory --root . --write` after new measurement files changed the caller scan; all statuses retained (`pending=55`, `ported=267`); `--check` passes.
- `research/receipts/t11_132_6_rust_quality_audit.md` — this receipt.
- `research/receipts/t11_132_6-measurements/**` — raw scan files, capped test/clippy output, diffs, host/memory/disk snapshots, gate outputs, blob-size check.
- **Not changed:** `Cargo.toml`, `Cargo.lock`, any existing `.py`, any existing test/fixture, `TODO.md`, derived reports, hooks/scripts/CI, thresholds/decisions.

## 2. Audit scope and method

- Scope: `src/tools/**` and `src/bin/**` (614 `.rs` files, 562,652 lines; largest modules listed in `largest_modules.txt`, e.g. `src/tools/emit.rs` 45,068 lines, `src/tools/shape.rs` 10,116, `src/tools/dropin.rs` 7,332).
- Exact scan commands are saved in `audit_scan_commands.txt`; raw counts/samples are in the files cited per category. This is a bounded sample-and-scan audit, not an exhaustive formal proof.
- Test/production split approximation: per-file lines before the first `#[cfg(test)]`. Files with interleaved test modules may have some test code counted as production (notably `emit.rs`); counts are treated as approximate and reported as such.

### Category counts and findings

| Category | Measured evidence | Finding / action |
|---|---|---|
| Excessive cloning | `.clone()` occurrences: 9,842 before → 9,839 after (`clone_total_count.txt`, `clone_total_count_after.txt`). Production-scan matching lines: 8,540 before → 8,538 after (`clone_production_count.txt`, `clone_production_count_after.txt`). Top production files: `verify.rs` 232, `arith_derive/fold.rs` 153, `dev_research_scheduler_schedule.rs` 151, `mathematical_transaction.rs` 134 (`clone_top_production_after.txt`). | Most sampled clones are ownership-required at `J`/JSON, `Rc<Term>`/`Rc<Type>` or struct-to-JSON boundaries. Three clearly avoidable clone expressions removed on two lines in touched modules: evidence excerpt clone (hash before move) and two closure-value clones (move `BTreeMap` into manifest after extracting unit counts). Remaining high-count modules deferred to avoid semantic risk. |
| Dynamic JSON where typed structures belong | `serde_json::Value` occurrences: 0; `PValue`: 11,751; `Json`: 11,100; `J::`: 12,458 (`dynamic_json_counts_labeled.txt`; `serde_json_samples.txt` is empty). | The ports use custom dynamic JSON enums (`Json`/`PValue`/`J`) pervasively, with typed domain structs present in some modules (e.g. `postcond`). No crate-wide JSON-to-domain rewrite was attempted; residual risk recorded. |
| Python-style dynamic / stringly dispatch | 294 `match ... .as_str()` sites (`stringly_dispatch_count.txt`; samples in `stringly_dispatch_samples.txt`). | Concentrated in CLI argument dispatch and port-parity tables (e.g. `tekmerion.rs`, `mutation_harness.rs`, bin CLIs). No safe broad refactor; deferred. |
| Unbounded subprocess execution | Production `Command::new` sites: 144 before → 142 after (`prod_command_new_sites_before.txt`, `prod_command_new_sites_after.txt`), across 60 files after; sparse tool wrapper references: 122 lines in 27 files (`subprocess_helper_uses.txt`). | Fixed `sealed_clean_image` `ocamlobjinfo` (30 s timeout, 64 MiB bounded output, process-group kill) and `ocamlc -version` (30 s, 1 MiB). Remaining unbounded examples found and deferred: `evidence_store` `run_filter` gzip/xz pipes, `dev_todo_tracker_tracker` git log/rev-parse, `calculus_metrics_util` git show/rev-parse, `challenge`/`fcdist` git head, and others; each needs its own output-limit/streaming decision. |
| Panics in production paths | Production-scan matching lines after: `.unwrap()` 939 in 104 files (was 940), `.expect(` 191, panic-family macros 95 (includes doc-comment `todo!()` hits in `arith_derive/lift.rs`); `src/bin` production panic-primitive lines 29 → 28 (`audit_counts_summary.txt`, `prod_unwrap_by_file_after.txt`, `prod_expect_by_file.txt`, `prod_panic_macro_by_file.txt`, `prod_panics_src_bin_before.txt`/`_after.txt`). | Fixed two production panic risks: detach-log fallback `unwrap()` became a structured error, and `Suite::cli` now records `empty argv` instead of indexing `argv[0]`. Remaining sampled risks include JSON-field `.unwrap()` in `modular_arith` and stack/required-manifest invariants in `evidence_store`; guarded invariants (e.g. `argv.rs` short option `len()==2`, `split_once('=')` guarded by `contains('=')`) were left. No sweep. |
| Nondeterministic iteration | 17 files use `HashMap`/`HashSet`, 121 matching lines (`hashmap_files.txt`, `rust_quality_counts.txt`). | Inspection found output paths use `BTreeMap`/sorted vectors or maps are membership/lookup/cache-only (e.g. `concrete_counterexample` sorts statuses; `evidence_store` summary members are `BTreeMap`; `receipts_dfs` counter keeps insertion order; `engine_prediction` keeps ordered prediction list). One deterministic-output issue fixed: `postcond::semantic_key` role validation now sorts binding names, so duplicate/empty role error messages are stable. Residual risk: map iteration was not exhaustively proven for every site. |
| Excessive test duplication | 2,096 `#[test]` occurrences across 285 test `.rs` files under `tests/` plus 899 inline tests under `src/tools`+`src/bin` (`test_total_recursive.txt`, `inline_test_count.txt`). Top files: `tests/tools_arith_derive.rs` 186, `tests/native.rs` 71, `tests/obligations.rs` 68. Helper duplication: `fn temp_dir` 31 files, `fn copy_dir` 18, `fn run_bin` 22, `fn repo_root` 37 (`test_helper_duplication.txt`). | Real overlap exists in test-support helpers and per-port fixture test files. Consolidation deferred: touching existing tests/fixtures is out of scope and risks regressions. New test is self-contained and bounded. |
| Fixture drift / golden brittleness | 94 `include_str!` sites total; 24 test files; 37 `include_str!("../src/...")` source-text checks; 7 `read_to_string` checks on `src/tools`/`src/bin` (`source_text_checks.txt`, `fixture_scans.txt`); 3,288 fixture files, largest 678,292 bytes. | Existing source-text checks are brittle to refactors; none were changed. One new bounded source-text guard covers the `tekmerion.rs` detach panic fallback. Golden fixtures unchanged; parity suites passed. |
| Dependency proliferation | `Cargo.lock` packages: 11; `cargo tree --offline --prefix none` unique packages: 11 (`cargo_lock_packages.txt`, `cargo_tree_prefix_none.txt`, `dependency_count.txt`). Direct deps: `sha2 0.10` (lock 0.10.9), `libc 0.2` (lock 0.2.191). Transitive: `block-buffer`, `cfg-if`, `cpufeatures`, `crypto-common`, `digest`, `generic-array`, `typenum`, `version_check`. | Current direct deps suffice; no dependency added or removed; `Cargo.toml`/`Cargo.lock` untouched. |

## 3. Targeted fixes and regression tests

### 3.1 `src/tools/redteam_common.rs`

- `Suite::cli` now guards `argv.is_empty()` and records `actual_rc=null`, `actual_outcome="empty argv"`, `refused=false`, command `""` through `add_record`, instead of panicking at `argv[0]`.
- `Suite::add_record` computes `sha256_bytes(excerpt.as_bytes())` before moving `excerpt` into the JSON array, removing one unnecessary clone.
- Behavior change only on previously panicking input; normal command execution unchanged.

### 3.2 `src/tools/sealed_clean_image.rs`

- `ocamlobjinfo` delegates to `ocamlobjinfo_with_timeout(h_dir, obj, OCAML_TOOL_TIMEOUT_MS)` (`OCAML_TOOL_TIMEOUT_MS = 30_000`).
- The helper runs the tool through `subprocess::run` with `SubprocessOptions { timeout_ms, max_output_bytes: OCAML_OBJINFO_MAX_OUTPUT_BYTES (64 MiB), ..default }`, giving process-group (`setsid`) isolation and TERM→KILL group cleanup on timeout. Timeout, truncated output and non-zero exit return structured errors instead of parsing partial output.
- `ocamlc -version` now runs through the same bounded helper (30 s, 1 MiB cap) and is treated as optional (`Null` on failure/timeout).
- `closure_units` is computed before the manifest is built and `closure` is consumed with `into_iter()` into `dependency_closure`, removing deep clones of all parsed closure documents while preserving `BTreeMap` manifest order.
- Failing/missing tool error text now includes the wrapper error message; parity fixture tests pass.

### 3.3 `src/tools/postcond.rs`

- `ArithmeticExpr::semantic_key` sorts binding names (`sorted_bindings`) before checking empty/duplicate roles. Error messages such as duplicate-role ownership are now deterministic rather than depending on `HashMap` iteration order. Successful-key rendering is unchanged.

### 3.4 `src/bin/tekmerion.rs`

- `spawn_detached` duplicates the log handle with `log_file.try_clone()`; on error it now calls `emit_error` with `StructuredError::new(ErrorClass::Internal, "cannot duplicate detach log …")` instead of falling back to `fs::File::create(&log_path).unwrap()`. Normal detach path unchanged.

### 3.5 New test `tests/t11_132_6_rust_quality.rs`

Five tests (all passing, 0.83 s):
1. `redteam_empty_argv_is_recorded_without_panicking` — asserts the recorded record shape, `empty argv`, and evidence hash.
2. `postcond_duplicate_and_empty_roles_are_reported_in_name_order` — asserts exact deterministic error messages `"duplicate semantic role \`same\` shared by \`a\` and \`b\`"` and `"empty semantic role for \`a\`"`.
3. `sealed_clean_image_ocamlobjinfo_captures_stdout` — fake executable script, checks captured stdout parsing.
4. `sealed_clean_image_ocamlobjinfo_timeout_kills_the_process_group` — fake `ocamlobjinfo` traps TERM, spawns `sleep 30 &`, records its PID; calls `ocamlobjinfo_with_timeout(..., 300)`, asserts error `timed out after 300ms`, elapsed < 5 s (payload finished 0.83 s total for all five tests), and the sleep PID is gone.
5. `tekmerion_detach_log_fallback_has_no_panic_unwrap` — bounded source-text guard that the panic fallback is removed and the structured error remains.

### 3.6 Fix diff summary

`fix_diff.patch` (225 lines) and `numstat`:

```text
16	5	src/bin/tekmerion.rs
3	1	src/tools/postcond.rs
18	2	src/tools/redteam_common.rs
56	19	src/tools/sealed_clean_image.rs
```

## 4. Actual commands and results

### Memory and disk before/after

`free -g` (`free_g.txt` / `free_g_final.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          86          29           0          11          39
Swap:            125         125           0
               total        used        free      shared  buff/cache   available
Mem:             125          86          36           0           3          39
Swap:            125         125           0
```

Disk final (`disk_final.txt`): `/dev/nvme0n1p1  1.3T  1.2T   45G  97% /mnt/1tb_kingston` (45G free, above the 3 GB floor). All capped runs were preceded by `free -g` showing 39 GiB available (≥ 3×8 GiB).

### New regression test (capped 8G, offline, Python-free)

```sh
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_132_6_rust_quality
```

Actual output tail (`cargo_test_t11_132_6.txt`, rc=0):

```text
running 5 tests
test postcond_duplicate_and_empty_roles_are_reported_in_name_order ... ok
test tekmerion_detach_log_fallback_has_no_panic_unwrap ... ok
test redteam_empty_argv_is_recorded_without_panicking ... ok
test sealed_clean_image_ocamlobjinfo_captures_stdout ... ok
test sealed_clean_image_ocamlobjinfo_timeout_kills_the_process_group ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.83s

cap.sh: group=3445410 rc=0 sampled_group_peak_rss_kb=6690324 max_process_vmhwm_kb=4633280 elapsed_s=29.611
```

### Focused existing suites affected by fixes

- `t11_131_6g_sealed_clean_redteam` (redteam + sealed-clean image parity; `cargo_test_t11_131_6g.txt`):

```text
running 9 tests
test fixtures_are_small_and_python_free ... ok
test selftest_missing_server_refusals_parity ... ok
test sealed_clean_batch_plan_and_functions_parity ... ok
test capture_binding_cli_parity ... ok
test sealed_perf_gate_candidate_refusals_and_functions_parity ... ok
test sealed_clean_capture_refusal_and_plugin_source_parity ... ok
test sealed_clean_image_audit_and_build_parity ... ok
test sealed_preflight_parity ... ok
test redteam_corpus_and_pipeline_parity ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.72s

cap.sh: group=3458572 rc=0 sampled_group_peak_rss_kb=58020 max_process_vmhwm_kb=33708 elapsed_s=3.055
```

- `cargo test --offline --lib postcond::tests` (`cargo_test_postcond_lib.txt`, rc=0): `test result: ok. 55 passed; 0 failed; 0 ignored; 0 measured; 1274 filtered out; finished in 0.00s`; cap line `rc=0 ... elapsed_s=25.376`.
- Detach tests (`cargo_test_detach.txt`, filtered `detach` on `t11_133_8_flight_recorder` and `t11_130_observability`, rc=0):

```text
running 1 test
test t11_130_6_budgets_stall_signal_and_detach ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.96s

running 1 test
test t11_133_8_wait_timeout_interrupted_and_detach_reconnect_are_bounded ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.32s

cap.sh: group=3463585 rc=0 sampled_group_peak_rss_kb=51016 max_process_vmhwm_kb=35120 elapsed_s=1.654
```

### Compile warnings and clippy

- `cargo clippy --version`: `clippy 0.1.98 (88d9e12ae1 2026-08-18)`; `rustc 1.98.0`, `cargo 1.98.0` (`clippy_version.txt`, `toolchain.txt`).
- Capped clippy attempt:

```sh
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo clippy --offline --lib
```

Actual result (`clippy_lib.txt`, `clippy_summary.txt`, `clippy_errors.txt`): `rc=101`; `error: could not compile \`tekmerion\` (lib) due to 6 previous errors; 1007 warnings emitted`. The 6 errors are pre-existing deny-by-default clippy lints outside the changed files:

```text
error: equal expressions as operands to `==` (src/tools/acceleration_policy.rs:1144)
error: this comparison involving the minimum or maximum element ... always true or false (src/tools/dev_corpus_mod.rs:445)
error: this comparison involving the minimum or maximum element ... always true or false (src/tools/mutation_harness.rs:1330)
error: this loop never actually loops (src/tools/sealed_manifest_build.rs:47)
error: this loop never actually loops (src/tools/sealed_manifests.rs:1181)
error: this loop never actually loops (src/tools/sealed_spend.rs:230)
```

- Normal test-profile build emitted `\`tekmerion\` (lib) generated 213 warnings` (unused imports/variables/mut etc; `cargo_test_t11_132_6.txt`). Warnings in touched files (`redteam_common.rs:446 too_many_arguments`, `sealed_clean_image.rs:358 needless as_bytes`, `sealed_clean_image.rs:745 unused_mut`) are pre-existing and unchanged in kind; no new warning was introduced by the fixes.
- Honest note: `.github/workflows/ci.yml` runs `cargo clippy --offline --all-targets -- -D warnings`; this tree does **not** pass that gate because of the pre-existing diagnostics above. Fixing them was deferred as unrelated/higher-risk than the requested targeted fixes.
- Default dev profile `cargo run` without memory-friendly profile overrides (debuginfo=2, codegen-units=1) failed under the 8G cap with `rustc-LLVM ERROR: out of memory` (`port_inventory_check_dev_default_oom.txt`, rc=101, `max_process_vmhwm_kb=7678384`). Re-running with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0` (matching the already recorded test profile workaround) succeeded. This is a pre-existing host/build limit, not a new regression.

### Gates

```text
port_inventory --root . --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516025 markdown_bytes=50997

python_runtime_gate --root . --list-exceptions
PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16

receipt_lint research/receipts
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

(Exact captured files: `port_inventory_check.txt`, `port_inventory_write.txt`, `python_runtime_gate.txt`, `receipt_lint.txt`.)

## 5. Git status, protected paths and blob sizes

`git status --short` (`git_status_final.txt`):

```text
 M research/rust-port-inventory.json
 M research/rust-port-inventory.md
 M src/bin/tekmerion.rs
 M src/tools/postcond.rs
 M src/tools/redteam_common.rs
 M src/tools/sealed_clean_image.rs
?? research/receipts/t11_132_6-measurements/
?? research/receipts/t11_132_6_rust_quality_audit.md
?? tests/t11_132_6_rust_quality.rs
```

Protected checks: `git status --porcelain -- '*.py'` produced no lines; `wc -l research/axis-a/proof-consultations.jsonl` = `0`. No proof tree, `.bench/ml_files`, answer text or protected `.bench` path was opened or listed.

Blob-size check (`blob_sizes.txt`, `blob_over_limit.txt`, limit `8,388,608` bytes): max size 516,025 bytes (`research/rust-port-inventory.json`), over-limit count 0. All new/changed files and measurement artifacts are below 8 MiB.

## 6. Honest limits and residual risk

- The audit is a bounded scan/sample over 614 files; counts for production code use the first `#[cfg(test)]` cutoff and are approximate for files with interleaved tests. Not every clone, unwrap, subprocess, `HashMap` or fixture site was manually reviewed.
- Only four targeted behavior changes were made; the large structural issues (pervasive dynamic JSON enums, stringly CLI dispatch, many unbounded `Command::new` sites, high production unwrap counts, test-helper duplication, source-text checks) remain recorded risks and were deliberately not rewritten.
- Clippy fails on 6 pre-existing deny-by-default lints and 1,007 warnings; the default dev-profile build OOMs under 8G on this host. Neither was hidden or worked around by raising the cap; profile overrides used for tests/checks are documented above.
- No Python runtime, network, kernel/HOL proof, sealed capture or protected answer path was invoked. `cargo`/`rustc`, `git`, `rg`, `awk` and standard shell utilities were used. No commit, push, branch switch or amend was performed.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
