# T11.139.22 — Semantic coverage and capability metrics

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `22ba9d8fc947eb1025d46b03a1cfb21079238da9`.
- **Status:** implementation, report and receipt delivered in the working
  tree; no git write operation was performed. The two pre-existing untracked
  files (`Tekmerion 898 proof compiler roadmap.md`,
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
  were not read, added or modified.
- **Scope:** TODO item T11.139.22 only: a native Rust derived metrics tool and
  report covering autonomous construction, checked outcomes, semantic coverage
  (instructions→relationships and `FWD_MISSING_EQUATION`), residual independent
  atoms and computational expenditure per routine, plus tests, receipt and
  measurements. No coverage, admission, ledger, sealed, decision,
  `TODO.md`, `README.md`, `CHANGELOG.md` or historical receipt file was
  edited. No protected proof/query path was read. No build of
  `target/release/*` and no refreeze was performed.
- **Measurement directory:**
  `research/receipts/t11_139_semantic_coverage_metrics_measurements/`.
- **No Python** command, script, test, harness or `.py` edit was used.
  Native Rust/OCaml/shell/`jq`/`awk`/`sha256sum` only. Delegated commands were
  launched through `tools/python_free_launch.sh` where practical; the exception
  and its negative control are recorded in §5.

## 1. Anchors before and after

Before work (`anchors_before.txt`, verbatim):

```text
535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68  research/sealed/frozen.json
d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e  tools/bridge.ml
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

After work (`anchors_after.txt`) is identical; its verbatim contents and the
final lint outputs are recorded in §6.

## 2. Tool design and exact metric definitions

New native Rust tool (not on the verdict path):

- library module `src/tools/semantic_coverage_metrics.rs` (registered in
  `src/tools/mod.rs`);
- CLI binary `src/bin/semantic_coverage_metrics.rs`;
- CLI: `--root DIR`, `--out-json PATH`, `--out-md PATH`, `--write`,
  `--check` (non-zero on mismatch), `--json`;
- default outputs: `research/axis-a/semantic-coverage-metrics.json` and
  `research/axis-a/semantic-coverage-metrics.md`;
- schema `tekmerion.semantic-coverage-metrics/1`, task `T11.139.22`;
- deterministic sorted JSON and Markdown; every input is hashed into
  `provenance` (`path`, `sha256`, `bytes`, `role`); missing, renamed,
  malformed or mutually inconsistent inputs fail closed with exit code 1.

The tool reuses existing machinery rather than duplicating a subsystem:
`csv::parse_dicts`, `json::parse_exact` / `measurement_util::PValue`,
`sha256::hex` and `measurement_util::write_text_atomic`. It consumes the
existing derived ledgers (`coverage.csv`, `coverage-summary.json`,
`clean-provenance-status.json`, `answer-self-containment.json`,
`marginal-cost.json`, `construction-records/*.construction.json`,
`observations/*/observation.json`) and committed historical evidence logs; it
does not re-derive the official evaluator or kernel outcomes.

Explicit definitions (also emitted in the JSON `definitions` object):

- **Autonomous construction:** counts over the 286 `official_accepted` rows
  of `research/axis-a/coverage.csv` (`construction_kind` = prefix before `:`
  in the ledger `construction` field; ledger `solver` and `provenance`
  fields), plus the committed construction-record fields (`method`,
  `emitter_reproduces`, `independently_constructed`, `hand_choices`,
  `sealed_verdict`). Cross-checked against `coverage-summary.json` and
  `marginal-cost.json`.
- **Checked outcomes:** ledger status counts from `coverage.csv`
  (cross-checked against `coverage-summary.json`); strict self-contained and
  pending-repair counts from `clean-provenance-status.json` (cross-checked
  against the 286 row statuses of `answer-self-containment.json`); exact
  submission/acceptance statuses absent or unchanged; bound-observation
  verdict fields read directly from the 253 committed
  `observations/*/observation.json` files whose task set equals the
  `self_contained` row set.
- **Instructions→relationships (bounded):** for each fixed saved emitter log
  line carrying `last=` and `accumulate=[...]`, `span_positions =
  last_step_index + 1` and `accumulate_steps` is the length of the emitted
  accumulator-equation step list; `accumulate_fraction =
  accumulate_steps / span_positions` (6 decimals, half-up). Only five fixed
  logs are measured; the remaining rows are reported as not available rather
  than inferred.
- **`FWD_MISSING_EQUATION`:** the pre-kernel refusal token emitted by
  `src/tools/emit.rs` when a required product/add/sub step in the simulated
  forward-Montgomery/const-mul-mod span has no accumulator equation. The tool
  scans a fixed list of 14 committed historical evidence/transcript files for
  the literal token and records occurrences in the T11.138 documentation
  receipt separately. It does **not** derive per-routine refusal counts from
  code; per-routine counts are `null` because no scanned transcript records a
  `FWD_MISSING_EQUATION` refusal.
- **Residual independent atoms:** `latest_observed` parses six fixed
  committed capture logs (`===CLOSED===` means 0 residual independent atoms
  for that tracked routine); `history_observed` parses saved quotient-atom
  refusal lines (`count=`, `rows=`), Stage-A residual system TSV row counts,
  and the `tomont_p256` split-limit dump header (`n_atoms`, `n_rows`,
  `n_bounds`, `bad`, `split`, `forced`) plus the `FWD_SPLIT_LIMIT` token line.
  This is a bounded history, not an obstruction census of all unsupported
  rows.
- **Computational expenditure per routine:** aggregate numbers are read from
  `marginal-cost.json` `current_summary` (`measured_sessions_total`,
  receipt-footer counts, measured construction-linked rows). Per accepted row,
  `construction_receipt_elapsed_s` and `construction_receipt_kernel_sessions`
  are included only when `construction_receipt_measured` is true;
  `observed_peak_rss_kb` is the committed bound-observation capture peak
  (`resource.peak.max_process_vmhwm_kb`, or the maximum over
  `resource.peak_lines[].max_process_vmhwm_kb` when that list is present).
  The full 286-row per-routine table is in the JSON `per_routine` array.

Fixed committed evidence inputs (all hashed in the report `provenance`):
the five core ledgers; 14 construction records; 253 observation JSON files
(combined sorted digest); the five saved emitter logs; the four latest CMUL
capture logs; two T11.139.27 tomont capture logs; the `mulx` verification and
`tomont_p256` split dump/refusal files; the two CMUL quotient-refusal lines;
four Stage-A residual TSVs; the two emission gate TSVs; the four capture
console transcripts; and the T11.138 documentation receipt.

## 3. Measured results (verbatim from the generated report)

`key_metrics.txt` was produced by the following `jq` command from
`research/axis-a/semantic-coverage-metrics.json`; its verbatim content:

```text
accepted=286
unsupported=612
official_failure=0
strict_self_contained=253
pending_repair=33
generated=242
transplanted=44
solver_free=212
solver_assisted=74
construction_records=14
emitter_records=12
hand_guided_records=1
templated_records=1
hand_choice_count_sum=3
bound_observations=253
observation_checked=253
observation_hyp_zero=253
observation_frees_zero=253
observation_mask_1_2_3=253
observation_peak_max_kb=1636632
instructions_routines=5
instructions_accumulate_steps_sum=216
instructions_span_positions_sum=359
instructions_fraction_sum=0.601671
fwd_per_routine=null
fwd_transcript_token_occurrences=0
fwd_transcript_files_with_token=0
fwd_documentation_occurrences=1
residual_tracked=6
residual_latest_closed=6
residual_latest_sum=0
expenditure_measured_rows=5
expenditure_peak_rows=253
measured_kernel_sessions=2795
measured_elapsed_s=106201.075
```

Additional measured values in the committed report (verbatim sections of
`research/axis-a/semantic-coverage-metrics.md`):

- **Instructions→relationships** table: `cmul_p256` 25/42 = 0.595238;
  `cmul_p256_alt` 29/54 = 0.537037; `cmul_p384_alt` 35/65 = 0.538462;
  `cmul_p521_alt` 37/80 = 0.462500; `tomont_p256` 90/118 = 0.762712; `mulx`
  verification `mulx_steps_total=24`, `accumulate_steps_total=90`,
  `missing_mulx_count=0`.
- **Residual independent atoms:** latest six tracked routines are `closed`
  with residual 0 (CMUL p256/p256_alt/p384_alt/p521_alt, tomont p256/p256_alt;
  inner capture elapsed/peak recorded in the report). Historical observed
  residual counts: 4/42 and 4/43 quotient atoms (`shld` refusal lines), Stage-A
  systems 12/14/6/7 atoms, and `tomont_p256` split dump `bad=7 split=5`
  (`n_atoms=181`, `n_rows=118`, `n_bounds=362`, `forced=12`, `limit=4`).
- **Construction records:** 14 records, methods `emitter` 12,
  `hand-guided` 1, `templated` 1; `emitter_reproduces=true` 14;
  `independently_constructed=false` 14; `sealed_verdict.status=CHECKED` 14
  with `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`; exposure classes
  `development-exposed` 6, `not-recorded` 8.
- **Bound observations:** 253 files, all `verdict.status=checked`,
  `nhyps=0`, `nfrees=0`, `axiom_mask_ids=[1,2,3]`; peak RSS measured for all
  253 (max `1636632` KiB).
- **Computational expenditure:** 5/286 accepted rows have measured
  construction-receipt elapsed/kernel sessions; 253/286 have an observation
  peak RSS; aggregate footer totals `kernel_sessions=2795`,
  `elapsed_s=106201.075`, `max_session_s=901.026`, `nonzero_rc=513`,
  `receipts_with_measured_footer=63`, `construction_receipts_referenced=51`.

## 4. Commands and verbatim outputs

### 4.1 Report write and check

```text
$ python_free_launch.sh -- target/debug/semantic_coverage_metrics --root . --write
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
semantic_coverage_metrics: wrote research/axis-a/semantic-coverage-metrics.json and research/axis-a/semantic-coverage-metrics.md accepted=286 strict_self_contained=253

$ python_free_launch.sh -- target/debug/semantic_coverage_metrics --root . --check
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
semantic_coverage_metrics: OK accepted=286 strict_self_contained=253
```

### 4.2 Targeted test (`targeted_test.out`)

```text
running 3 tests
test derived_metrics_have_honest_provenance_and_committed_report_matches ... ok
test missing_renamed_or_inconsistent_inputs_fail_closed ... ok
test write_and_check_parity_and_tampered_report_refusal ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.72s

cap.sh: group=29 rc=0 sampled_group_peak_rss_kb=11074148 max_process_vmhwm_kb=11118820 elapsed_s=338.538
```

### 4.3 Full no-fail-fast suite

The suite was first launched through `tools/python_free_launch.sh` as the
general rule prefers. Inside that boundary two pre-existing tests that
themselves spawn bubblewrap failed for the environment reason
`bwrap: Creating new namespace failed: nesting depth or ... (ENOSPC)` /
`dev_jail: backend=none`; the complete sandboxed log is preserved as
`full_cargo_test_sandboxed.out` and its summary as
`full_suite_sandboxed_summary.txt`. This is a nested-namespace/host
environment negative result, not a failure introduced by this task (neither
test references the new tool). The suite was then rerun natively under the
same 16G cap (still one heavy command at a time, `free -g` saved in
`free_before_full_suite_native.txt`); the verbatim full log is
`full_cargo_test.out` and its summary `full_suite_summary.txt`:

```text
Running tests/t11_139_semantic_coverage_metrics.rs (target/debug/deps/t11_139_semantic_coverage_metrics-d07c708ecbf05527)

running 3 tests
test derived_metrics_have_honest_provenance_and_committed_report_matches ... ok
test missing_renamed_or_inconsistent_inputs_fail_closed ... ok
test write_and_check_parity_and_tampered_report_refusal ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.72s

test_result_lines=575 passed=4740 failed=0
cap.sh: preflight memory available_gb=88 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=33878 rc=0 sampled_group_peak_rss_kb=1468256 max_process_vmhwm_kb=1383792 elapsed_s=1139.546
```

The native full suite exited `rc=0` with `failed=0`.

## 5. Honest limits and negative results

- **`FWD_MISSING_EQUATION` per-routine counts are not available from committed
  evidence.** The fixed transcript scan finds zero occurrences in 14 files;
  the literal token appears only in the T11.138 documentation receipt. The
  report records `per_routine_counts=null` and does not substitute a code-path
  count.
- **Instructions→relationships is a bounded measurement** over five fixed
  saved emitter logs with complete `last=`/`accumulate=[...]` records; the
  remaining accepted and unsupported rows have no complete saved log in the
  fixed evidence set and are listed as not measured.
- **Computational expenditure is sparse per routine:** measured construction
  receipts cover 5/286 accepted rows, bound-observation peak RSS covers
  253/286, and the 33 pending-repair rows have neither. Observation peak RSS
  is one capture's `max_process_vmhwm_kb`, not total development cost.
- **Residual atom counts are bounded history** from saved CMUL/tomont
  dumps and Stage-A residual systems, not a census of all unsupported rows.
- **Sandboxed full-suite negative control:** running the full suite inside
  `python_free_launch.sh` produced nested-bubblewrap failures in
  `dev_jail::test_dev_jail_check_reports_a_working_backend` and
  `sealed_spend_gate::real_public_tomont_plan_only_gate_if_release_emitter_present`
  (details in `full_cargo_test_sandboxed.out`); the native rerun passed all
  4740 tests with 0 failed.
- `research/axis-a/observations/index.json` is a historical partial index
  (256 entries: 223 admitted, 33 refused) and is not used as the denominator;
  the tool reads the 253 committed observation files directly.

## 6. Files written, lints and anchor verification

Files written (all below 8 MiB; sizes in `blob_sizes.txt`, digests in
`sha256sums.txt` inside the measurements directory):

- `research/axis-a/semantic-coverage-metrics.json`
- `research/axis-a/semantic-coverage-metrics.md`
- `src/tools/semantic_coverage_metrics.rs`
- `src/bin/semantic_coverage_metrics.rs`
- `tests/t11_139_semantic_coverage_metrics.rs`
- `src/tools/mod.rs` (one module registration line added)
- `research/receipts/t11_139_semantic_coverage_metrics.md` (this receipt)
- `research/receipts/t11_139_semantic_coverage_metrics_measurements/`
  (`anchors_before.txt`, `anchors_after.txt`, `free_before_*.txt`,
  `report_write.out`, `report_check.out`, `targeted_test.out`,
  `full_cargo_test.out`, `full_cargo_test_sandboxed.out`,
  `full_suite_summary.txt`, `full_suite_sandboxed_summary.txt`,
  `key_metrics.txt`, `receipt_lint.out`, `todo_lint.out`,
  `freeze_verify.out`, `frozen_artifact_verify.out`, `blob_sizes.txt`,
  `sha256sums.txt`).

Lint and verification outputs are recorded verbatim in the corresponding
files under the measurements directory (`anchors_after.txt`,
`receipt_lint.out`, `todo_lint.out`, `freeze_verify.out`,
`frozen_artifact_verify.out`); final command results:

```text
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=96618 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
$ target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```
