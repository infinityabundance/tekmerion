# T11.139.16 — Full self-test validation under compliant resources

- **Status:** working tree; not committed or pushed (orchestrator handles version control).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `e4306df3621f7c32e95cbcb549aa630847fb612e`.
- **Scope:** complete `tools/selftest.sh` execution under compliant caps; smallest
  principled Cargo resource configuration fix; exact failure accounting; docs,
  TODO progress, regenerated index, and this receipt.
- **Receipt:** this file, with verbatim measurements under
  `research/receipts/t11_139_full_selftest_validation_measurements/`.

## 1. Disclosures and compliance

**Python rule (AGENTS.md section 11).** No Python was used for any script, edit,
build, test, measurement or verification. No interpreter version or path probe
occurred; no `.py` file was edited. All commands were shell, Cargo/rustc, OCaml,
git and committed Rust tools. **Inherited interpreter launch in the committed
shim test (disclosed):** `tools/selftest.sh` section 1c runs
`tools/no-python-shim/selftest.sh`, which (when `hf` is on `PATH`) runs
`PATH="$SHIM:$PATH" hf --help` to verify the shim does not break `hf`. On this
host `hf` is a pipx script with an absolute interpreter shebang, so that one
compatibility check starts the host interpreter; it was inherited from the
committed T11.139.9/T11.139.15 shim selftest, makes no repository change, and
its output is used only for the shim-compatibility line. The alongside
`tools/python_free_launch_selftest.sh` run restricts `PATH` for that sub-check
and reports `SKIP hf not installed` / `no-python-shim selftest: OK`, and all
repository gates and the runtime-gate suite were run natively.

**Scope and protected data.** No engine, bridge, admission, coverage, ledger,
sealed, split-limit or freeze change; no refreeze; no sealed/protected target or
held-out evaluation; the decision-0043 official evaluator was not run. The
pre-existing untracked files `Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were not
touched.

**Resources.** Every heavy command ran through `tools/cap.sh`, one at a time;
`free -g` and `df -h` were recorded before each run. The cap was `20G`
(3x preflight requires 60 GiB; recorded available memory was 60–85 GiB and the
preflight verdict was `allow` each time; peak sampled group RSS was at most
10.7 GB and no cap fired). The 16G per-proof default was not raised for any
proof. At task start the project volume had 6.8 GB free (100% used). Only
git-ignored, rebuildable build cache was deleted: `target/debug/incremental`
(63 GB) and `target/debug/deps`/`target/debug/.fingerprint` entries older than
2026-12-26 22:00 (97.5 GB). Free space then was 161 GB, never fell below 152 GB
during the runs, and was 153 GB at the end (above the 3 GiB floor). Scratch
directories `.bench/t11_139_16_scratch` and `.bench/t11_139_16_basecheck` were
deleted. The selftest's mutation harness rewrote the tracked
`mutation-report.json`; its content is preserved at
`..._measurements/mutation-report_invalid_mutants.json` and the tracked file was
restored to HEAD. `lifecycle-report.json` was unchanged.

**Outer-cap interaction (disclosed).** The first `python_free_launch_selftest`
run was wrapped in an outer `tools/cap.sh 8G`. Its five nested capped probes
returned `rc=75` (`heavy-session lock busy`) because the bubblewrap PID
namespace changes the ancestor relationship used for nested-lock reuse
(`python_free_launch_selftest_outer_cap_lock_conflict.out`). The wrapper's heavy
subcommands are already individually capped by `tools/cap.sh`; the rerun
without an outer cap passed (`INSIDE SUMMARY pass=330 fail=0`;
`OUTSIDE SUMMARY pass=19 fail=0`; `python_free_launch_selftest: OK pass=19`).

## 2. Selftest inspection and smallest principled fix

`tools/selftest.sh` runs (1) OCaml syntax parse of `trace/exptrace_failure.ml`,
(1b) `tests/cert_bounds_selftest.sh` (OCaml exact-rational checks), (1c)
`tools/no-python-shim/selftest.sh`, (2–4) `bash -n tools/run_traces.sh` plus
Cargo `--self-test`/self-test-style runs of `run_traces_inject`, `attempt_id`,
`attempt_lifecycle`, `patch_wrapper`, `trace_conformance`, (2d) `run_traces.sh`
argument parsing, (5) `cargo test --test write_through`, and, only when
`SELFTEST_SKIP_HEAVY` is not `1`, (6a) `cargo test --offline`, (6b)
`cargo run --bin mutate`, (7) `cargo run --bin mutate_lifecycle`. It uses no
Python and launches no agent. The runtime-gate coverage is inherited through
(6a) `cargo test --offline` (which contains
`tests/t11_131_8a_python_runtime_gate.rs`, including
`test_python_runtime_gate_real_repository_is_clean`) and section 1c runs the
PATH-shim selftest; the launch-boundary selftest is an alongside check.

The previous compile out-of-memory failure came from unconstrained debug
profile information and parallel Cargo work. The smallest principled fix adds
caller-overridable Cargo defaults at the top of `tools/selftest.sh`; no test,
assertion, or section was removed or weakened:

```diff
@@ -10,6 +10,21 @@
 set -u
 set -o pipefail

+# T11.139.16: keep the self-test's Cargo builds bounded (AGENTS.md section 7a).
+# Self-tests do not need debug info, one build/test job bounds rustc and test
+# process allocation, and disabling the incremental cache avoids gigabytes of
+# rebuild state. Callers may override any value explicitly.
+: "${CARGO_PROFILE_DEV_DEBUG:=0}"
+: "${CARGO_PROFILE_TEST_DEBUG:=0}"
+: "${CARGO_BUILD_JOBS:=1}"
+: "${RUST_TEST_THREADS:=1}"
+: "${CARGO_INCREMENTAL:=0}"
+export CARGO_PROFILE_DEV_DEBUG CARGO_PROFILE_TEST_DEBUG \
+  CARGO_BUILD_JOBS RUST_TEST_THREADS CARGO_INCREMENTAL
+printf 'selftest: CARGO_PROFILE_DEV_DEBUG=%s CARGO_PROFILE_TEST_DEBUG=%s CARGO_BUILD_JOBS=%s RUST_TEST_THREADS=%s CARGO_INCREMENTAL=%s\n' \
+  "$CARGO_PROFILE_DEV_DEBUG" "$CARGO_PROFILE_TEST_DEBUG" "$CARGO_BUILD_JOBS" \
+  "$RUST_TEST_THREADS" "$CARGO_INCREMENTAL"
+
 ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
```

`tools/cap_cargo.sh` cannot wrap the whole script (it requires the command after
`--` to be `cargo` and would hold the one heavy-session lock against nested
`cap.sh` calls), so the whole script was run under `tools/cap.sh` with the
script's own bounded environment. `tools/cap.sh` works outside the launch
sandbox; the selftest was run in the supervising shell because its test suite
includes nested bubblewrap and host-systemd probes whose behavior the launch
sandbox intentionally changes.

## 3. Commands, verbatim results and resource lines

Preflights and commands are stored verbatim in `..._measurements/free_before_*.txt`,
`..._measurements/disk_before_*.txt` and `..._measurements/command_*.txt`.

### 3.1 Light path (`SELFTEST_SKIP_HEAVY=1`) — all sections 1–5 pass

```text
$ tools/cap.sh --timeout 1800 20G -- env SELFTEST_SKIP_HEAVY=1 TMPDIR=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_16_scratch bash tools/selftest.sh
cap.sh: preflight memory available_gb=60 requested_cap_kb=20971520 required_available_kb=62914560 safety_factor=3 verdict=allow override=0
selftest: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 CARGO_INCREMENTAL=0
...
=== 1/7 ... === OK: trace/exptrace_failure.ml parses.
=== 1b/7 ... === carry-cert bound checks: 34, failures: 0; OK: cert_bounds_selftest passed
=== 1c/7 ... === no-python-shim selftest: OK; OK: no-python-shim selftest passed
=== 2/7 ... === OK: tools/run_traces.sh parses; OK: run_traces_inject self-test passed
=== 2b/7 ... === OK: attempt_id self-test passed
=== 2c/7 ... === OK: attempt_lifecycle self-test passed
=== 2d/7 ... === OK: an unknown option is rejected; OK: --proof is parsed and a missing path is reported; OK: --proof and a theorem name are mutually exclusive
=== 3/7 ... === OK: patch_wrapper self-test passed
=== 4/7 ... === OK: trace_conformance self-test passed
=== 5/7 ... === test result: ok. 3 passed; 0 failed; OK: write-through self-test passed
=== 6/7 heavy checks skipped (SELFTEST_SKIP_HEAVY=1) ===
SELF-TEST PASSED
cap.sh: group=3586230 rc=0 sampled_group_peak_rss_kb=10708212 max_process_vmhwm_kb=10678400 elapsed_s=466.946
```

Full output is `..._measurements/selftest_skip_heavy.out` (419,329 bytes).

### 3.2 Complete `tools/selftest.sh` (all sections) — 2 checks fail (pre-existing)

```text
$ tools/cap.sh --timeout 3600 20G -- env TMPDIR=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_16_scratch bash tools/selftest.sh
cap.sh: preflight memory available_gb=85 requested_cap_kb=20971520 required_available_kb=62914560 safety_factor=3 verdict=allow override=0
selftest: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 CARGO_INCREMENTAL=0
```

Section outcomes (verbatim `OK:`/`FAIL:`/`SELF-TEST` lines are in
`..._measurements/selftest_full.out`, 771,815 bytes):

| Section | Outcome |
| --- | --- |
| 1/7 OCaml syntax | pass |
| 1b/7 cert_bounds_selftest (34 checks, 0 failures) | pass |
| 1c/7 no-python-shim selftest | pass |
| 2/7 run_traces.sh syntax + run_traces_inject self-test | pass |
| 2b/7 attempt_id self-test | pass |
| 2c/7 attempt_lifecycle self-test | pass |
| 2d/7 run_traces.sh argument parsing (3 checks) | pass |
| 3/7 patch_wrapper self-test | pass |
| 4/7 trace_conformance self-test | pass |
| 5/7 write-through test (3 passed) | pass |
| 6/7a `cargo test --offline` | **FAIL**: `--lib` 1384 passed, 2 failed (same two pre-existing tests) |
| 6/7b `cargo run --bin mutate` | pass, but vacuously: all 16 sites `INVALID_MUTANT`, valid mutants 0 |
| 7/7 `cargo run --bin mutate_lifecycle` | **FAIL**: baseline suite failed with the same two `--lib` failures (rc=2) |

```text
FAIL: cargo test --offline failed
R01: INVALID_MUTANT
...
R16: INVALID_MUTANT
refusal sites: 16
valid mutants: 0  killed: 0  survived: 0
OK: cargo run --bin mutate passed
=== 7/7 lifecycle mutation harness (cargo run --bin mutate_lifecycle) ===
baseline suite failed with fault-injection enabled
...
test result: FAILED. 1384 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.39s
FAIL: cargo run --bin mutate_lifecycle failed
SELF-TEST FAILED: 2 check(s) failed
cap.sh: group=3943465 rc=1 sampled_group_peak_rss_kb=4207324 max_process_vmhwm_kb=4041600 elapsed_s=403.690
```

Both failures are the two pre-existing library tests shown below; section 6a
stops at the library target in the selftest (the separate no-fail-fast run in
§3.3 enumerates all targets). Note the 6b harness re-test
(`..._measurements/mutate.out`) completes in 418.4 s at 4.1 GB peak with the same
16/16 `INVALID_MUTANT` result; its scratch copy excludes `research/`, while
`src/tools/emit.rs` test compilation uses `include_str!` on a research input, so
every mutant is a compile error classified `INVALID_MUTANT` (pre-existing
harness defect; zero valid mutants is not a mutation-score pass).

### 3.3 Full Rust suite (section 6a content) with `--no-fail-fast`

```text
$ tools/cap.sh --timeout 3600 20G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 CARGO_INCREMENTAL=0 cargo test --offline --no-fail-fast
```

Clean run after measurement files were moved out of the repository
(`..._measurements/full_cargo_test_no_fail_fast_clean.out`, 3,592,598 bytes):

```text
targets_with_test_result=569 passed=4642 failed=96 ignored=9 measured=0 filtered=0
96 failing tests (96 failure blocks); 33 test targets failed
cap.sh: group=3790821 rc=101 sampled_group_peak_rss_kb=1426832 max_process_vmhwm_kb=1345240 elapsed_s=863.440
```

The complete failing-test list is `..._measurements/failing_test_names.txt`.
The failing targets are the library target plus 32 integration targets
(`portability_scan`, `readme_release_identity`, `t11_118_16`,
`t11_118_18`, `t11_118_20`, `t11_128_doctrine_laws`, `t11_130_16`,
`t11_130_observability`, `t11_131_2a`, `2b`, `3`, `4`, `6a`, `6b`, `6c`, `6e`,
`6f`, `7d`, `7h`, `8a` through `8g`, `t11_131_9`, `t11_132_4`,
`t11_133_9`, `t11_136_7`, `xcii232_lint_gate`, `xcii30_identity`).

Representative exact failure lines:

```text
thread 'tools::config::tests::declared_binary_vars_match_the_source' panicked at src/tools/config.rs:501:9:
the TEKMERION_* variables the binary reads and ENV_VARS disagree (source set has TEKMERION_PROP_TRACE; ENV_VARS does not)
thread 'tools::coverage::tests::filters_narrow_rows_by_arch_and_status' panicked at src/tools/coverage.rs:1047:9:
left: 154; right: 151
thread 'repository_executable_files_carry_no_absolute_paths' panicked at tests/portability_scan.rs:87:5:
tools/no-python-shim/README.md: ["/mnt/", "/home/"]; tools/python_free_launch_selftest.sh: ["/home/"]
thread 'readme_coverage_ledger_matches_summary_and_csv' panicked at tests/readme_release_identity.rs:247:29:
JSON key "x86" is not an integer
thread 'historical_generation_matches_recorded_python_outputs' panicked at tests/t11_131_2b_evidence_dimensions.rs:341:5:
left rows 283 ... right rows 279
thread 'bridge_fwd_cert::bridge_call_sites_route_through_dispatcher' panicked at tests/t11_131_8d_batch/bridge_fwd_cert.rs:361:5:
assertion failed: !after.contains("INT_ARITH_TAC")
thread 'research_scheduler::all_twelve_refusals_accounted_exactly_once' panicked at tests/t11_131_8e_batch/research_scheduler.rs:76:31:
schedule: Refusal("coverage-by-op.csv montsqr unsupported 40 != 38 computed")
```

Every failure is pre-existing at the starting HEAD `e4306df3`: the only tracked
working-tree change at test time was `tools/selftest.sh` (no Rust source, test
fixture, ledger, or generated-data change; `git diff --stat` shows 15 added
lines in that file only), and the clean rerun after removing the new measurement
directory from the repository gave the same 96 failures. The dominant clusters
were introduced by commits already in the starting HEAD: T11.139.14 (283-row
ledger refresh against 279-row fixtures/README/derived outputs), T11.139.15
(committed portability paths in `tools/no-python-shim/README.md` and
`tools/python_free_launch_selftest.sh`), and other already-committed
regeneration/hash drift (e.g. `frozen.json` digest, script-assembly hash,
`tools/sparse_linear_cert.rs` capture hash, `TEKMERION_PROP_TRACE` declaration,
`coverage-by-op.csv` reconstruction). `CHANGELOG.md` already discloses
pre-existing fixture/report drifts after T11.139.14. These were not fixed:
doing so would require regenerating/editing test fixtures, README ledgers and
source outside this task's allowed writes and would be unrelated bug-fixing.

To verify one of these at base HEAD independently, `git archive HEAD` was
extracted to a scratch tree and the current native `port_acceptance --root
<base-tree> --check` reproduced the stale generated-ledger refusal
(`..._measurements/base_head_port_acceptance_check.out`, rc=1).

### 3.4 Prebuild measurement

`tools/cap.sh --timeout 2400 20G -- env ... cargo test --offline --no-run`
finished in 285.6 s (sampled peak 6.6 GB; 4m45s reported by Cargo for the
remaining test targets). The bounded debug=0 configuration removes the former
compile out-of-memory failure; the previous debug-profile compile failure is not
reproduced.

### 3.5 Python prevention inheritance (verified alongside)

- `tests/t11_131_8a_python_runtime_gate.rs` in the full no-fail-fast run:
  **12 passed, 0 failed**; `test_python_runtime_gate_real_repository_is_clean ... ok`
  (`..._measurements/full_cargo_test_no_fail_fast_clean.out`).
- Standalone targeted test under `tools/cap.sh 16G`:
  `test_python_runtime_gate_real_repository_is_clean ... ok; test result: ok. 1 passed; 0 failed`
  (`..._measurements/runtime_gate_test.out`).
- `python_runtime_gate --root . --list-exceptions`:
  `PYTHON_RUNTIME_GATE_OK files=68 lines=12780 exceptions=0`.
- `port_inventory --root . --check`:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621522 markdown_bytes=51581`.
- `port_acceptance --root . --check` and `port_parity --root . --check`:
  both fail pre-existing on `stale-or-differs research/rust-port-acceptance-matrix.json`
  (rc=1; reproduced at base HEAD by the git-archive check above).
- `tools/python_free_launch_selftest.sh`: **OK pass=19**; inside sandbox
  **pass=330 fail=0**; discovered candidates 291, masked targets 121.
- `tools/no-python-shim/selftest.sh` (section 1c): **OK**.

## 4. Resource summary (verbatim lines/files)

| Run | free -g available | cap | sampled peak (kB) | max VmHWM (kB) | elapsed (s) |
| --- | --- | --- | --- | --- | --- |
| light selftest (skip heavy) | 60 GiB | 20G | 10,708,212 | 10,678,400 | 466.946 |
| complete selftest | 85 GiB | 20G | 4,207,324 | 4,041,600 | 403.690 |
| build all tests (`--no-run`) | 67 GiB | 20G | 6,608,780 | 6,549,704 | 286.229 |
| full `cargo test --offline --no-fail-fast` | 79 GiB | 20G | 1,426,832 | 1,345,240 | 863.440 |
| `mutate` | 83 GiB | 20G | 4,133,536 | 3,997,648 | 418.422 |
| `mutate_lifecycle` | 79 GiB | 20G | 9,660,220 | 9,661,884 | 651.657 |
| runtime-gate test | 67 GiB | 16G | 47,964 | 36,292 | 1.659 |
| repo gates | 67 GiB | 8G | 531,140 | 373,336 | 4.272 |
| port_parity gate | 67 GiB | 8G | 128,052 | 136,776 | 2.847 |

All preflight lines had verdict `allow` with `safety_factor=3`. Disk free
before/after the heavy runs was 161/159 GiB (light) and 152/152 GiB (complete),
with 153 GiB free at receipt writing.

## 5. Changed/added files (working tree; orchestrator commits)

- `M tools/selftest.sh` — bounded Cargo defaults and env echo; no assertions removed.
- `M TODO.md` — T11.139.16 progress (item remains open).
- `M research/todo-index.json`, `M research/todo-index.md` — regenerated with
  `target/debug/todo_index --root .`.
- `M README.md`, `M CHANGELOG.md` — concise T11.139.16 status notes.
- `A research/receipts/t11_139_full_selftest_validation.md` — this receipt.
- `A research/receipts/t11_139_full_selftest_validation_measurements/` — verbatim
  command, preflight, output and summary files; largest file 3,592,598 bytes
  (all files individually under the 8 MiB limit).
- `mutation-report.json` was restored to HEAD after the selftest 6b run; its
  invalid-mutant report copy is in the measurements directory.

## 6. Checks (post-receipt, verbatim)

```text
$ target/debug/python_runtime_gate --root . --list-exceptions
PYTHON_RUNTIME_GATE_OK files=68 lines=12782 exceptions=0
$ target/debug/port_inventory --root . --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621522 markdown_bytes=51581
$ bash -n tools/selftest.sh
(exit 0; selftest_syntax_ok)
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99486 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The TODO index was regenerated with `target/debug/todo_index --root .`:

```text
todo_index: wrote research/todo-index.json (2164836 B) and research/todo-index.md (1298562 B); total=3672 open=2071 done=1601 active=116 open_backlog=1955 archive=1601
```

Evidence blob sizes (largest five; all below 8,388,608 bytes):

```text
3592598 research/receipts/t11_139_full_selftest_validation_measurements/full_cargo_test_no_fail_fast_clean.out
771815 research/receipts/t11_139_full_selftest_validation_measurements/selftest_full.out
419329 research/receipts/t11_139_full_selftest_validation_measurements/selftest_skip_heavy.out
272121 research/receipts/t11_139_full_selftest_validation_measurements/python_free_launch_selftest.out
206688 research/receipts/t11_139_full_selftest_validation_measurements/repo_gates.out
```

Working-tree diff summary at check time (nothing committed or pushed):

```text
 CHANGELOG.md             | 13 +++++++++++++
 README.md                |  2 ++
 TODO.md                  |  1 +
 research/todo-index.json |  4 +++-
 research/todo-index.md   |  2 +-
 tools/selftest.sh        | 15 +++++++++++++++
 6 files changed, 35 insertions(+), 2 deletions(-)
```

Untracked additions are this receipt and its measurements directory; the two
pre-existing untracked files remain untouched. `receipt_lint` scanned this
receipt with 0 offenders. Version control remains with the orchestrator.
