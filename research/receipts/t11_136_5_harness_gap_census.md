# T11.136.5 — hand-guided dev-row classification and `never_emitted` census status

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
`ebd3a22360f5d8694f31e3bae83ffee69bd02ecb`. No git write was performed; the
work is left in the working tree for orchestrator verification and publication.
No `.py` file was created, edited, renamed or deleted. No protected path was
opened for modification and no answer text was read. Raw outputs are under
`research/receipts/t11_136_completion_audit_measurements/`.

## Scope and result

`dev_row_freeze_census` now reads committed per-corpus classification metadata
and reports a marked hand-guided row whose emitter refusal matches the recorded
signature as `never_emitted`, with a precise reason, instead of `drifted`. It
counts `never_emitted` separately and makes `--check` succeed when genuine
drift, input drift and errors are zero, while still reporting
`all_rows_reemitted=false`. Unmarked rows remain strict: an unmarked mismatch
still counts as `drifted` and fails the check. Emitter behavior and OCaml
answering are unchanged; no OCaml proof strategy was ported.

## Files changed or created

- `research/dev-corpus/mont/hand-guided-rows.json` (new) — committed
  data-driven classification metadata with schema
  `tekmerion.dev-row-hand-guided/1`, source citations
  (`research/receipts/t11_137_intake_and_montmul_width_regression.md`,
  `research/dev-corpus/mont/README.md`,
  `research/receipts/t11_136_5_9_dev_rows_and_cgroup_workers.md`) and the
  seven marked tasks:
  - `arm.bignum_madd_dev_n4.BIGNUM_MADD_DEV_N4_CORRECT`
  - `arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT`
  - `arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT`
  - `arm.bignum_montmul_dev_n6.BIGNUM_MONTMUL_DEV_N6_CORRECT`
  - `arm.bignum_montmul_dev_n7.BIGNUM_MONTMUL_DEV_N7_CORRECT`
  - `arm.bignum_montmul_dev_n8.BIGNUM_MONTMUL_DEV_N8_CORRECT`
  - `arm.bignum_montmul_dev_n9.BIGNUM_MONTMUL_DEV_N9_CORRECT`
  Each entry records `classification=hand-guided`,
  `emitter_status=never_emitted`, a reason, source, and the recorded emitter
  refusal signature.
- `src/tools/dev_row_freeze_census.rs` — optional per-corpus
  `hand-guided-rows.json` loader with schema/field/duplicate/unknown-task
  validation (hashed into report `inputs`), `HandGuidedMark` on rows,
  `never_emitted` classification only when the emitter exits nonzero with a
  stderr line matching the recorded refusal signature, `zero_genuine_drift`
  in counts and top level, `never_emitted` in the summary line, and check/exit
  behavior that rejects any drift/input-drift/error while keeping
  `all_rows_reemitted=false`.
- `tests/t11_120_dev_row_freeze_census.rs` — positive and negative controls:
  marked refusal reports `never_emitted` and write/check passes; wrong refusal
  signature stays `drifted`; input drift on a marked row stays `input-drift`;
  a marked row the emitter actually re-emits reports `reemitted`; unknown
  task metadata fails closed.
- `research/dev-corpus/mont/README.md` — hand-guided labels for the montmul
  widths 4..9 / madd n4 helper construction and a table row for the metadata
  file.
- `research/receipts/t11_120-measurements/dev_row_freeze_census.json` and
  `research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json`
  — regenerated natively with the sanctioned `--write` tool (identical bytes;
  see `key_digests.txt`).
- `research/receipts/t11_136_5_harness_gap_census.md` (this receipt) and
  `research/receipts/t11_136_completion_audit_measurements/`.

## Commands and verbatim outputs

### Census reports and checks

```text
$ target/debug/dev_row_freeze_census --root .
dev_row_freeze_census: rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false
```

```text
$ target/debug/dev_row_freeze_census --root . --write
dev_row_freeze_census: wrote research/receipts/t11_120-measurements/dev_row_freeze_census.json bytes=205999 rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false

$ target/debug/dev_row_freeze_census --root . --out research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json --write
dev_row_freeze_census: wrote research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json bytes=205999 rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false
```

```text
$ target/debug/dev_row_freeze_census --root . --check
dev_row_freeze_census: OK report=research/receipts/t11_120-measurements/dev_row_freeze_census.json rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false

$ target/debug/dev_row_freeze_census --root . --out research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json --check
dev_row_freeze_census: OK report=research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false
```

The seven rows and emitter refusals recorded in
`dev_row_census_never_emitted.json`:

```text
arm.bignum_madd_dev_n4.BIGNUM_MADD_DEV_N4_CORRECT	never_emitted	...; emitter-refusal: unrecognised postcondition equality shape
arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT	never_emitted	...; emitter-refusal: REFUSED by structure ... (reason=montgomery-word-no-nprime-multiply)
arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT	never_emitted	...; emitter-refusal: REFUSED by structure ... (reason=montgomery-word-limb-count)
arm.bignum_montmul_dev_n6.BIGNUM_MONTMUL_DEV_N6_CORRECT	never_emitted	...; emitter-refusal: REFUSED by structure ... (reason=montgomery-word-no-nprime-multiply)
arm.bignum_montmul_dev_n7.BIGNUM_MONTMUL_DEV_N7_CORRECT	never_emitted	...; emitter-refusal: REFUSED by structure ... (reason=montgomery-word-limb-count)
arm.bignum_montmul_dev_n8.BIGNUM_MONTMUL_DEV_N8_CORRECT	never_emitted	...; emitter-refusal: REFUSED by structure ... (reason=montgomery-word-limb-count)
arm.bignum_montmul_dev_n9.BIGNUM_MONTMUL_DEV_N9_CORRECT	never_emitted	...; emitter-refusal: REFUSED by structure ... (reason=montgomery-word-limb-count)
```

Exact full JSON rows and reasons are in
`research/receipts/t11_136_completion_audit_measurements/dev_row_census_never_emitted.json`.
Both census reports have the same SHA-256
`844cd1c9be7521b1d2761c30c072a3d3492b4fc16654c44c56fe83cafd48298a`
(`key_digests.txt`).

### Tests and controls

```text
$ cargo test --offline --test t11_120_dev_row_freeze_census
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
```

The 5 tests include `fresh_fixture_reemits_every_row_deterministically_and_check_passes`,
`drifted_row_is_reported_and_check_fails_closed`,
`hand_guided_marked_refusal_reports_never_emitted_and_check_passes`,
`hand_guided_mark_does_not_mask_wrong_refusal_input_drift_or_real_emission`, and
`input_drift_and_missing_or_renamed_inputs_fail_closed`. Full output is in
`tests_affected_t11_136.txt` and `cargo_test_t11_131_6a_attempt2.txt` (the
latter is the attempt-2 suite log).

## Honest limitations

- The census still reports `all_rows_reemitted=false` and `reemitted=48` of
  `rows_total=55`. The seven rows are hand-guided development-corpus rows
  constructed via committed OCaml helpers, not emitted by the Rust emitter;
  this receipt makes no re-emission, benchmark-coverage or synthesis
  statement.
- `never_emitted` is only accepted when the marked row's inputs match their
  committed digests and the emitter exits nonzero with the recorded refusal
  signature. Changing the refusal text, crashing, timing out, tampering an
  input, or emitting a valid plan all leave the row outside `never_emitted`
  (reported as `drifted`, `input-drift`, or `reemitted` respectively).
- The optional per-corpus metadata file is generic, but only `mont` currently
  has one. Removing it makes the seven rows unmarked and the check fails as
  drift, so deletion does not silently pass.
- No emitter code, proof bridge, OCaml helper strategy or census report
  producer was changed beyond the classification logic above. No derived
  port-inventory write was performed by this item; see the completion audit
  receipt for its current-tree handling.
