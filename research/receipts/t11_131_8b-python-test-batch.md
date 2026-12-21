# T11.131.8b — second test batch ported to native Rust (no Python runtime)

Task: T11.131.8b. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Working tree started clean at `1ef1eb19`. All changes remain uncommitted in the
working tree for orchestrator publication; no branch switch, commit, amend or
push was performed. No `.py` file was added, edited or deleted. No protected
proof or answer path was opened; `research/axis-a/proof-consultations.jsonl`
remains at 0 lines.

## Deliverables

Tests and support:

- `tests/t11_131_8b_python_test_batch.rs` — integration test target declaring the
  support module and 14 batch modules under `tests/t11_131_8b_batch/`.
- `tests/t11_131_8b_support/mod.rs` — shared bounded `TempDir`, binary path
  map, CLI runner, JSON parsing and SHA-256 helpers. No Python interpreter.
- `tests/t11_131_8b_batch/` — `bridge_cache_retention`, `arith_boundary`,
  `rate_confidence_report`, `xcii710_event_trace`,
  `generic_width_instantiation`, `prereg_invariants`,
  `evidence_source_identity`, `current_evidence_certificate_join`,
  `spent_eligibility`, `dev_jail`, `select_sealed_targets`,
  `concrete_counterexample`, `sealed_clean`, `xcii771_mutation_survivors`.

Native tool fix exposed by a ported test:

- `src/tools/arith_boundary.rs` — `find_mod_decls` now recognises restricted
  Rust module visibility (`pub(crate) mod exact_int;`) in addition to `mod` and
  `pub mod`. The committed repository check was refusing the real
  `src/tools/arith_derive/exact_int.rs` as unregistered even though `mod.rs`
  declares it. The existing T11.131.7e arith-boundary parity test still passes
  (`cargo_test_7e_arith.txt`).

Inventory and receipt artefacts:

- `research/rust-port-inventory.overrides.json` — the 15 test rows are marked
  `ported` with this receipt, target owner
  `tests/t11_131_8b_python_test_batch.rs`, and notes naming the module and test
  counts.
- `research/rust-port-inventory.json` and `.md` — regenerated with
  `target/debug/port_inventory --write`; `--check` passes.
- `research/receipts/t11_131_8b-measurements/` — raw logs and summaries listed
  below.

## Port matrix

Full matrix in `research/receipts/t11_131_8b-measurements/test_port_matrix.md`.
Test names and counts are from the final `cargo test` log (`cargo_test_8b.txt`):

```text
module                              tests   source test file
bridge_cache_retention                  9   tests/test_bridge_cache_retention.py
arith_boundary                          6   tests/test_arith_boundary.py
rate_confidence_report                  6   tests/test_rate_confidence_report.py
xcii710_event_trace                     5   tests/test_xcii710_event_trace.py
generic_width_instantiation             4   tests/test_generic_width_instantiation.py
prereg_invariants                      10   tests/test_t111120_final_prereg.py + tests/test_t111121_outcome_labels.py (5 + 5)
evidence_source_identity                 7   tests/test_evidence_source_identity.py
current_evidence_certificate_join       5   tests/test_current_evidence_certificate_join.py
spent_eligibility                       8   tests/test_t11_118_6_spent_eligibility.py
dev_jail                                3   tests/test_dev_jail.py
select_sealed_targets                   4   tests/test_select_sealed_targets.py
concrete_counterexample                 8   tests/test_concrete_counterexample.py
sealed_clean                            6   tests/test_sealed_clean_batch.py
xcii771_mutation_survivors              4   tests/test_xcii771_mutation_survivors.py
total                                  85   15 Python test files
```

## Honest limits, retired assertions and pre-existing drift

- `tests/test_xcii710_event_trace.py`'s live comparison of the committed
  `research/experiments/xcii710/upstream-baseline.json` against the full
  42 MB `.bench/s2n-bignum-bench/problems.json` is retired in the bounded Rust
  test. The port preserves the fixture predicate/count test and asserts that
  the committed baseline round-trips canonically through
  `render_upstream` with its recorded totals. The bounded test does not read
  the large public dataset.
- `tests/test_t111121_outcome_labels.py` recorded tool pins for three files that
  changed after the OTS-anchored continuation preregistration (`tools/cap.sh`,
  `tools/cap_rss.sh` in `1ef1eb19`; `tools/rss_sampler.py` in `8f9115ac`) as
  shown in `tool_pin_history.txt`. The ported test verifies every non-drifted
  tool pin and allows only those three known historical drifted pins; it does
  not claim current parity for them.
- OTS anchor checks in `prereg_invariants.rs` use the native offline
  `ots_status::parse_ots` parser to verify the anchored file digest against the
  prereg/wrapper SHA-256 values. The prototype's external `.bench/ots-venv/bin/ots`
  client is not spawned because it is a Python venv script; the native parser
  verifies the same anchored digest without a Python runtime.
- `dev_jail.rs` replaces the prototype's inline Python probe and Python selector
  invocation with a POSIX `/bin/sh` probe and the native
  `select_sealed_targets` binary inside `tools/dev_jail.sh`. Host proof-root
  entries are only checked with `lstat` metadata; protected proof content is not
  read, and the exposure log is checked unchanged at 0 lines.
- `tools/sealed_clean_image.py` and `tools/sealed_clean_fork_server.ml` are read
  as committed source policy inputs by the sealed-clean source test; they are
  not executed and no Python runtime is invoked.
- No test in the new batch spawns `python3`; the scan in
  `python_free_scan.txt` records no matches. The only `Command::new` calls in
  the batch are the shared runner wrappers for native binaries and absolute CLI
  commands.

## Commands and verbatim outputs

`free -g` before the final test run (`free_g_before_tests.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          76          41           0           8          48
Swap:            125         122           3
```

Required capped test command (`cargo_test_8b.txt`; full log stored; excerpt and
cap summary line):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_8b_python_test_batch
running 85 tests
...
test result: ok. 85 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 46.57s
cap.sh: group=602281 rc=0 sampled_group_peak_rss_kb=468888 max_process_vmhwm_kb=263392 elapsed_s=46.882
```

Per-module test-name counts from that log (`cargo_test_8b.txt`):

```text
      6 arith_boundary
      9 bridge_cache_retention
      8 concrete_counterexample
      5 current_evidence_certificate_join
      3 dev_jail
      7 evidence_source_identity
      4 generic_width_instantiation
     10 prereg_invariants
      6 rate_confidence_report
      6 sealed_clean
      4 select_sealed_targets
      8 spent_eligibility
      5 xcii710_event_trace
      4 xcii771_mutation_survivors
```

Existing arith-boundary parity regression (`cargo_test_7e_arith.txt`):

```text
running 1 test
test arith_boundary_parity_and_refusals ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=600960 rc=0 sampled_group_peak_rss_kb=33536 max_process_vmhwm_kb=33820 elapsed_s=0.358
```

Repository arith-boundary check after the restricted-visibility fix
(`arith_boundary_check.txt`; last lines):

```text
arith_boundary: refusals=0
arith_boundary: check=ok
rc=0
```

`target/debug/port_inventory --write` and `--check`
(`port_inventory_write.txt`, `port_inventory_check.txt`):

```text
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=478215 markdown_bytes=50917
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=478215 markdown_bytes=50917
```

`target/debug/python_runtime_gate --root . --list-exceptions`
(`python_runtime_gate.txt`; summary line):

```text
PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16
```

`target/debug/receipt_lint` (`receipt_lint.txt`; summary line):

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

Python-free and no-`.py`-change scan (`python_free_scan.txt`):

```text
$ git status --short
 M research/rust-port-inventory.json
 M research/rust-port-inventory.md
 M research/rust-port-inventory.overrides.json
 M src/tools/arith_boundary.rs
?? research/receipts/t11_131_8b-measurements/
?? research/receipts/t11_131_8b-python-test-batch.md
?? tests/t11_131_8b_batch/
?? tests/t11_131_8b_python_test_batch.rs
?? tests/t11_131_8b_support/

$ grep -rn "python3" tests/t11_131_8b_python_test_batch.rs tests/t11_131_8b_support tests/t11_131_8b_batch
python3_matches=none

$ grep -rn "Command::new" tests/t11_131_8b_python_test_batch.rs tests/t11_131_8b_support tests/t11_131_8b_batch
tests/t11_131_8b_support/mod.rs:107:    let mut command = Command::new(bin_path(name));
tests/t11_131_8b_support/mod.rs:120:    let mut command = Command::new(&args[0]);

$ git status --short | grep "\.py$"
py_status=none

$ git diff --name-only -- "*.py"
py_diff_count=0

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Final `git status --short` (`git_status_final.txt`):

```text
 M research/rust-port-inventory.json
 M research/rust-port-inventory.md
 M research/rust-port-inventory.overrides.json
 M src/tools/arith_boundary.rs
?? research/receipts/t11_131_8b-measurements/
?? research/receipts/t11_131_8b-python-test-batch.md
?? tests/t11_131_8b_batch/
?? tests/t11_131_8b_python_test_batch.rs
?? tests/t11_131_8b_support/
```

Evidence blob sizes (`new_blob_sizes.txt`):

```text
$ sort -nr research/receipts/t11_131_8b-measurements/new_blob_sizes.txt | head -6
478215 research/rust-port-inventory.json
135650 research/rust-port-inventory.overrides.json
55793 research/receipts/t11_131_8b-measurements/cargo_test_8b.txt
50917 research/rust-port-inventory.md
47779 research/receipts/t11_131_8b-measurements/cargo_test_7e_arith.txt
39856 src/tools/arith_boundary.rs
$ awk '$1 >= 8388608' research/receipts/t11_131_8b-measurements/new_blob_sizes.txt | wc -l
0
```

## Orchestrator verification addendum

Re-run after subagent return:

- `cargo test --offline --test t11_131_8b_python_test_batch` under the 8G
  cap: `running 85 tests`; `test result: ok. 85 passed; 0 failed`, rc=0.
- `cargo test --offline --test t11_131_7e_boundary_access_dev_prototypes`
  under the 8G cap: `9 passed`, rc=0 (arith-boundary regression check).
- `target/debug/port_inventory --check`:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=478215 markdown_bytes=50917`.
- `target/debug/python_runtime_gate --root . --list-exceptions`:
  `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`.
- `target/debug/receipt_lint`: `0 offender(s)`.
- `target/debug/arith_boundary --check`: `refusals=0`, `check=ok`.
- `research/axis-a/proof-consultations.jsonl`: 0 lines.
- New test batch contains zero `python3` spawns (`grep` scan).
- Added T11.131.8b progress note to `TODO.md` (`252 ported / 70 pending`);
  regenerated derived reports with native binaries (all `--check` exit 0;
  `memory_ledger check` sha256
  `bebdd102d83ef5cfcd77a4fb0c3df0836ad5af19c68249474753407de48e74c5`,
  bytes 7,932,725; `todo_lint` OK, TODO.md 77,908 bytes; `receipt_lint` 0
  offenders). Refreshed the `t11_131_3` memory-ledger and
  performance-ambitions snapshot fixtures for the new lifecycle-receipt
  provenance digest; `t11_131_3_measurement_tools` now `13 passed`.
- No `.py` file was added, edited or deleted. Remaining blockers: 70 pending
  Python tests, 11 existing Rust tests still spawning `python3`, 16 inline-
  Python exceptions, then deletion ledger and final `.py` removal.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
