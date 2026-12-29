# T11.137 closure — review intake 2026-12-23 (all eight items)

- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  base HEAD `e0a036e5e229c025830bcaf5b61cf12c491b31b3` (checkpoint carrying the
  T11.137.6/.8 and T11.137.7 implementation packages).
- **Date:** 2026-12-29.
- **Scope:** close all eight T11.137 items with their receipts and actual
  command outputs, archive the section to `research/todo-archive/T11.137.md`,
  record decision 0056, and confirm the native chain and capped offline
  no-fail-fast Rust suite on the final tree. No coverage/admission ledger,
  protected query or sealed outcome evidence was changed; no `.py` file was
  created, edited, renamed or deleted.
- **Measurements:** `research/receipts/t11_137_closure_measurements/`
  (`finalize/` holds the final native-chain, fixture-refresh, full-suite and
  check outputs) plus the per-item measurement directories listed below.

## Anchors (verified at closure start)

```text
sha256(research/sealed/frozen.json) = 840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107
sha256(tools/bridge_fwd_mont.ml)    = c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83
sha256(tools/bridge.ml)             = d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e
sha256(tools/bridge_cmul.ml)        = c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27
sha256(target/release/emit)         = 8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75
sha256(target/release/emit_x86)     = bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f
freeze_sealed_engine --verify        = verify=ok
frozen_artifact verify               = verify=ok artifacts=2 store=research/sealed/artifacts
```

The finalize run re-checks the same anchors after all edits
(`finalize/anchors_after.txt`).

## Item closure (all eight items)

| Item | Closure evidence | Key result |
|---|---|---|
| T11.137.1 | `t11_137_7_byte_order_admission_base_ml_and_census.md` §2; `tests/t11_137_1_seven_atom_cancellation.rs`; `t11_138_pairs_off_validation_and_p384alt.md`; `t11_139_final_spend.md` | Offline generic conflict cancellation of the exact seven baseline bad atoms: `branch_elim --mode conflict` on the committed 41,940-byte dump (`9182a9da…`), `facts_derived>=21`, modular closure closed with zero residual bad atoms, explanations/certificates verified; test 3/0. Later live development `tomont_p384` checked (191/128) and sealed `x86.bignum_tomont_p384` `CheckedVerdict`. |
| T11.137.2 | `t11_137_2_modular_closure_solve.md`; `t11_137_2_root_and_rows.md`; `t11_137_2_carry_s36_contradiction.md`; `t11_137_2_sum_s37_and_output_write_check.md`; `t11_137_2_measurements/` | Saved 41,940-byte dump PASS with independently verified integer multipliers (joint 322 rows/22 mult; raw modular mode 9 exact remainder entries); generic `fwd_modular_reduce` wired before splits in `tools/bridge_fwd_mont.ml`; tests/fixtures and fail-closed remainder recorded; solver work refrozen. T11.135.1 remains open for its own broader acceptance. |
| T11.137.3 | `t11_137_intake_and_montmul_width_regression.md`; `t11_136_5_harness_gap_census.md`; `t11_136_5_9_dev_rows_and_cgroup_workers.md`; `research/dev-corpus/mont/hand-guided-rows.json` | Exact blocker: `classify_mont_word` (`src/tools/shape.rs`) refuses `montgomery-word-limb-count`/`montgomery-word-no-nprime-multiply`; widths 4..9 are hand-guided via committed OCaml helpers; census labels seven rows hand-guided `never_emitted` (`rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false`); no OCaml strategy ported (decision 0038). |
| T11.137.4 | `t11_137_intake_and_montmul_width_regression.md`; `t11_138_pairs_off_validation_and_p384alt.md`; `AGENTS.md` §11 | Rule 11 states that no Python is used for work, `.py` files are never edited, a version/path probe is unnecessary (log one line and continue), and the sole exception is read-only execution of committed frozen gate oracles named in the frozen oracle manifest. |
| T11.137.5 | This receipt; `TODO.md` section order | Required relative priority order preserved: T11.118, T11.120, T11.122, T11.123, T11.124, T11.125, T11.127, T11.128 after the review-intake sections; work dispatched sequentially one item/subagent at a time with no concurrent heavy runs. |
| T11.137.6 | `t11_137_6_8_dump_case_condition.md`; `t11_138_governance_and_baseline_vs_new_experiment.md` §5; `t11_137_6_8_dump_case_condition_measurements/` | Re-solve without pin forcing recorded; top-limb-not-max dumps (`aa797176…`, `13c46f7b…`) force `rem_32(sum_s37)=1` and fail closed on `rem_32((word_sub (word 0) sum_s21))`; live bridge dumps now carry bounded `case <id> <value>` lines (≤64) and header tokens `case=root|branch`, `case_conditions=<n>`; bridge selftest 448/0; native refreeze `frozen.json` `535daf1b…`→`840f5b0f…`, `bridge_fwd_mont.ml` `57bbddf2…`→`c3cbbd09…`, closure `7c03dd79…`→`92822331…`; release emitters/artifacts unchanged. |
| T11.137.7 | `t11_137_7_byte_order_admission_base_ml_and_census.md`; `t11_137_7_measurements/`; `research/axis-a/isa-semantics-model-allowlist.json`; decision 0056 | Owner-authorised 286-task census refresh (`3d5f5a41…`→`b1bfce00…`, rows=286, matches yes/no `240/46`→`146/140`, emitter source `f82990ba…`); `base.ml` classified from digest-matching copies (`4e08e32c…` 3,174 B; `0883b22b…` 2,515 B): zero proving constructs, loader only `shared_machine_semantics_loader_no_proofs`; allowlist `f5c26e44…` and `semantics_model_allowlist.rs` `c54f4abf…` wired into `admission_lifecycle::derive_semantics_model` and `admit_candidates::existing_admission_requirements`; tests lib 4/0, integration 4/0, `t11_139_admission_lifecycle` 9/0; five drift tests pass (`t11_131_7h` 11/0, `t11_131_2b` 12/0, `evidence_lifecycle` 26/0); honest strict count 253 self-contained accepted + 33 pending repair (probe `self_contained=16 unbound=17`). |
| T11.137.8 | `t11_138_governance_and_baseline_vs_new_experiment.md` §5; `t11_137_2_carry_s36_contradiction.md`; `t11_137_6_8_dump_case_condition.md` | (a) `rem_32(sum_s37)=0` + `carry_s48=1` infeasible with verified certificate (9 eq/17 bounds, `0 <= -1/2^64`), rem-only control `no_certificate_found`, carry-only control timeout 120 s recorded as timeout; (b) both top-limb-not-max sides force `rem_32(sum_s37)=1` and fail closed on `rem_32((word_sub (word 0) sum_s21))`; no-pin fact `rem_32(sum_s37)=0` equivalent to `carry_s36=0` and the two-version leftovers pattern recorded; live case field delivered. |

## Documented closure actions

- `research/todo-archive/T11.137.md` created with all eight items and an
  `Archive-record:` line per item; the T11.137 section was removed from
  `TODO.md` (`TODO.md` now 80,257 bytes before the index refresh).
- `research/decisions/0056-t11-137-closure-and-semantics-allowlist.md` records
  the case-condition field, the hash-only allowlist, the authorised census
  refresh and the closure boundaries.
- `README.md` "Current milestone" and `CHANGELOG.md` `[Unreleased]` carry the
  T11.137 closure entry with receipt/decision links.
- Checkpoint commit `e0a036e5e229c025830bcaf5b61cf12c491b31b3` published the
  case-field, allowlist and census packages before this closure record.

## Validation

The T11.137.6/.8 package recorded the capped offline no-fail-fast suite
immediately before the closure documentation edits
(`research/receipts/t11_137_6_8_dump_case_condition_measurements/full_suite.out`):

```text
targets=578 passed=4778 failed=0 ignored=9   (FULL_RC=0)
cap.sh: preflight memory available_gb=96 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1087873 rc=0 sampled_group_peak_rss_kb=1428508 max_process_vmhwm_kb=1344732 elapsed_s=1181.900
```

The finalize run for this closure re-ran the native chain in order (all 32
commands rc=0, including the memory-ledger build/validate/check/adjudicate,
ports, `xcii708`/`xcii713` and the final coverage/metamorphic/math passes),
re-generated any stale fixture through the native fixture-refresh protocol
(`fixture_refresh --check` expected `OK entries=12`, 12 entries and the
citation `246e1c006ed785c844abd6b7935b4fbef1a7ac67` preserved), and ran the
capped offline no-fail-fast Rust suite and all checks on the final tree. The
verbatim outputs (`free_before_*.txt`, `chain.log`, `targeted*.out`,
`full_suite*.out`, `checks/`, `anchors_after.txt`, `key_digests.txt`,
`sha256sums.txt`, `summary.txt`) are in
`research/receipts/t11_137_closure_measurements/finalize/`.

Checks recorded for this closure (all zero failures / OK): `receipt_lint .` and
`receipt_lint research/receipts` (0 offenders), `todo_lint --root .`,
`todo_index --root . --check`, `schema_conformance --root .` (breaking 0),
`fixture_refresh --root . --check` (`OK entries=12`), `math_dependency_metrics
--check`, `coverage_frontier_metamorphic --check`, `semantic_coverage_metrics
--check` (286 accepted, 253 strict self-contained), `research_dashboard
--check` (286/898), `construction-boundary --check`, `decision_0036_audit
--check --git-check`, `doctrine-laws --check`, `ots_status --check`,
`oracle_parity --verify-freeze`, port inventory/acceptance/parity `--check`,
`experiment_xcii708_report --check`, `experiment_xcii713_report --check`,
`freeze_sealed_engine --verify` and `frozen_artifact verify`.

## Honest limits

- The live dump case field is diagnostic metadata only: it does not change the
  solver, split plan or limits; `case` body lines are ignored by the parser and
  the header tokens are exposed; case lines are capped at 64.
- The `base.ml` allowlist applies only to the locked shared semantics loader
  and records hashes/classification only; it extracts no definition and does
  not unlock the proof tree. Legacy `evidence_metrics`/`re_adjudicate`
  locked-file reads were left unchanged and fail closed as recorded.
- The census refresh records current debug-emitter output; 140 rows record
  `matches=no` against accepted answers. No accepted answer, coverage row or
  admission record changed. The 16 byte-order rows remain pending sanctioned
  repair/admission (probe `self_contained=16`), so the honest strict headline
  stays **253 self-contained accepted + 33 pending repair**, not 262/269.
- T11.137.2's bridge wiring is present and tested, while T11.135.1 remains open
  for its own broader root/per-split acceptance; no claim beyond the recorded
  evidence is made.
- T11.137.3 is closed on the acceptance clause's exact-blocker branch: no
  montmul widths 4..9 recognition or restoration is claimed.
- One historical accidental `python3 --version` probe during the T11.137.7
  package is disclosed in its receipt and event log; no Python was used for
  work, edits, builds, tests or measurements.
- Coverage stays **286/898**, the 279-row historical evidence is preserved, and
  no protected target or sealed outcome evidence was accessed.
