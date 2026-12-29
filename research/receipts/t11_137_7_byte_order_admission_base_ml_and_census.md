# T11.137.7 — byte-order admission, `base.ml` classification, and emission-census refresh

## 1. Scope and anchors

This receipt records four work items:

1. a deterministic regression test for T11.137.1 proving that the committed
   seven-atom baseline conflict dump closes generically under the offline
   `branch_elim --mode conflict` route;
2. a content classification and hash-only allowlist for the locked shared
   `base.ml` machine-semantics loaders, wired into the admission path;
3. verification of the five previously failing drift tests and the honest
   strict self-containment counts, with a bounded emission probe;
4. the authorised 286-task emission-census refresh and its native derived
   ripple.

Anchors checked before and after the work (unchanged):

```text
$ sha256sum research/sealed/frozen.json tools/bridge_fwd_mont.ml tools/bridge.ml tools/bridge_cmul.ml target/release/emit target/release/emit_x86
840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107  research/sealed/frozen.json
c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83  tools/bridge_fwd_mont.ml
d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e  tools/bridge.ml
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
$ target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

The artifacts are the two new emitter `.xz` blobs under
`research/sealed/artifacts/sha256/` (3,053,420 and 3,078,540 bytes, each under
8 MiB), populated by the orchestrator's `frozen_artifact store` run
(`store=ok stored=2 total_store_bytes=129055316 budget_bytes=20971520`) and
verified above.

## 2. Part 1 — T11.137.1 seven-atom cancellation regression

- Copied `research/receipts/t11_138_measurements/baseline_tomont_refusal_dump.txt`
  byte-identically to `tests/fixtures/t11_137_1/baseline_7_atom_dump.txt`
  (41,940 bytes; sha256
  `9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1`; header
  `bad=7`).
- Added `tests/t11_137_1_seven_atom_cancellation.rs` (sha256
  `c563a03b2050eecd1351995082899b47c569367afdd15a89ec76fb4bd97eb1b3`),
  which runs `target/debug/branch_elim --mode conflict` on the fixture and
  asserts: the exact seven initial bad atom names, `mode=conflict_generalisation`,
  `criterion.met=true`, `facts_derived` at least 21, `criterion.modular_closure_closed=true`,
  `criterion.explanations_verified=true`, `criterion.certificate_verification_all_ok=true`,
  `modular_closure_direct.closed=true`, `new_residual_bad_count=0`, an empty
  `new_residual_binary_bad_atoms`, absence of a `bad_atoms` key, and
  determinism across repeated runs.

Verbatim test result:

```text
$ tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline -j1 --test t11_137_1_seven_atom_cancellation
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.31s
```

## 3. Part 2 — `base.ml` classification and hash-only allowlist

### 3.1 Content classification (read-only evidence)

The locked proof trees were not read or unlocked. The digest-matching readable
copies were read for classification and their digests match the recorded locked-tree
digests in `research/receipts/t11_139_admission_lifecycle.md` §3 and the
accepted observation records:

```text
$ sha256sum .bench/dropin/arm/proofs/base.ml .bench/dropin/x86/proofs/base.ml
4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0  .bench/dropin/arm/proofs/base.ml
0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527  .bench/dropin/x86/proofs/base.ml
  85 3174 .bench/dropin/arm/proofs/base.ml
  67 2515 .bench/dropin/x86/proofs/base.ml
$ sha256sum research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json research/axis-a/observations/x86__bignum_add__BIGNUM_ADD_CORRECT/observation.json
62b760090a38f9c7f0771df9024873248faf451b2d2b15cc8ef71e6cc7921cdc  research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json
52f91be65b4b2d06b6c1b6000669279839cc7b9d1f7e6e5f71f16a5469e8dafb  research/axis-a/observations/x86__bignum_add__BIGNUM_ADD_CORRECT/observation.json
```

Both observation records contain the respective `base.ml` digest verbatim.
Whole-word token scans (full evidence in
`research/receipts/t11_137_7_measurements/part2/base_ml_classification.txt`):

```text
arm/proofs/base.ml:
  prove 0, new_axiom 0, new_definition 0, theorem 0, LEMMA 0, _TAC 0,
  ASSUME 0, DISCH 0, let 0, load_path 0;
  loads 1, needs 7, loadt 18, prioritize_num 2, prioritize_int 1,
  prioritize_real 1, extra_word_CONV 4, update_database 1
x86/proofs/base.ml:
  prove 0, new_axiom 0, new_definition 0, theorem 0, LEMMA 0, _TAC 0,
  ASSUME 0, DISCH 0, let 0, load_path 0;
  loads 1, needs 7, loadt 16, prioritize_num 2, prioritize_int 1,
  prioritize_real 1, extra_word_CONV 3, update_database 1
```

No proving constructs are present; both files contain only loader and
background directives, justifying the classification
`shared_machine_semantics_loader_no_proofs`.

### 3.2 Committed allowlist

`research/axis-a/isa-semantics-model-allowlist.json` (1,449 bytes, sha256
`f5c26e4476d6e57be979a0d0b1b9cd25f91312a17e5069ba33b2cf38153ffcd9`) has schema
`tekmerion.isa-semantics-model-allowlist/v1`, task `T11.137.7`, and two entries:
`arm`/`arm/proofs/base.ml` (`4e08e32c…`, 3,174 bytes, hash-match source
`.bench/dropin/arm/proofs/base.ml`, observation source
`research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json`
sha `62b76009…`) and `x86`/`x86/proofs/base.ml` (`0883b22b…`, 2,515 bytes,
`.bench/dropin/x86/proofs/base.ml`, observation source sha `52f91be6…`). No raw
proof or loader content is stored.

`src/tools/semantics_model_allowlist.rs` (15,663 bytes, sha256
`c54f4abf64b745ea13c721e299ce235c03337770d58b3a7f696d38fa88ab3742`) provides
a fail-closed parser/validator (schema, task, description, allowed architectures,
path shape, 64-hex digest, byte bounds, exact classification, hash-match source
and observation source prefixes, duplicate refusal) and a locked lookup that
returns an allowance only when `fs::metadata` of the live
`.bench/s2n-bignum/<arch>/proofs/base.ml` fails. It is registered in
`src/tools/mod.rs`.

### 3.3 Production wiring

- `src/tools/admission_lifecycle.rs::derive_semantics_model`: loads the
  allowlist, refuses with `semantics-model-allowlist-mismatch` on a missing or
  malformed allowlist or a path/digest/byte mismatch, and adds the allowlist
  path, file digest, entry path, entry digest, classification, hash-match
  source, and observation source/digest fields to the returned derivation JSON.
- `src/tools/admit_candidates.rs::existing_admission_requirements`: on a failed
  `fs::metadata` of the locked `base.ml`, accepts when
  `locked_allowance(root, arch)` supplies a matching locked entry, keeps the
  `existing-admission:isa-semantics-model-unavailable` blocker when no entry
  matches, and reports an explicit allowlist error otherwise.
- Boundary left untouched: `src/tools/evidence_metrics.rs` and
  `src/tools/re_adjudicate.rs` still use their historical `semantics-model-missing`
  read paths; they were evaluated and left unchanged to avoid broad
  unrequested output changes in legacy/historical read paths. No other
  fail-closed check was weakened.

### 3.4 Tests

`tests/t11_137_7_semantics_model_allowlist.rs` (sha256
`27b59abb767047995a5f70d81d03c0079579bf6e9e782541d54bfc9f68e11f3a`) covers
the committed allowlist against the readable copies, the locked lookup,
derivation mismatch/missing/ok, and the allow-by-hash admission with
fail-closed controls. `tests/t11_139_admission_lifecycle.rs::arm_semantics_fixture`
also writes the allowlist fixture.

```text
$ cargo test --offline -j1 --lib semantics_model_allowlist
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1390 filtered out; finished in 0.01s
$ cargo test --offline -j1 --test t11_137_7_semantics_model_allowlist
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
$ cargo test --offline -j1 --test t11_139_admission_lifecycle
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

## 4. Part 3 — drift tests, strict counts, and emission probe

The five previously failing drift tests recorded in T11.120.8
(`t11_131_7h`: `xcii708_report_matches_python_fixture`,
`xcii713_report_and_demo_parsing_match_python_fixture`; `t11_131_2b`:
`cli_modes_match_recorded_python_outputs`,
`historical_generation_matches_recorded_python_outputs`; `evidence_lifecycle`:
`regenerated_dimensions_reproduce_the_hand_guided_row`) now pass: the 7h and
2b fixture targets were refreshed natively in earlier passes and the census
refresh updated the live parity fixtures natively; the orchestrator updated
the single stale pre-census summary assertion in `tests/evidence_lifecycle.rs`
to `currently_reproducible: yes=146 no=140 unknown=0` (25/0 at that point).

```text
$ cargo test --offline -j1 --test t11_131_7h_experiments_batch3
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.06s
$ cargo test --offline -j1 --test t11_131_2b_evidence_dimensions
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.01s
$ cargo test --offline -j1 --test evidence_lifecycle
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.06s
```

Strict counts and bounded probe (verbatim in
`research/receipts/t11_137_7_measurements/part3/`):

```text
$ target/debug/self_containment_status --check
self_containment_status: OK official_accepted=286 self_contained_accepted=253 pending_repair_unbound=33 strict_headline='253 self-contained accepted + 33 pending repair'
$ target/debug/clean_provenance_status --check
clean_provenance_status: OK official_accepted=286 strict_self_contained=253 included=1 post_lock_rows=10 excluded=9 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
$ target/debug/self_containment_repair --root . --write
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=33 repairable=0 repaired=0 pending_after=33 strict_headline="253 self-contained accepted + 33 pending repair" headline_updated=false
$ target/debug/self_containment_repair --root . --check
self_containment_repair: OK plan drift=false
$ tools/cap.sh --timeout 1800 8G -- target/debug/self_containment_repair --root . --write --probe-generation --probe-out .bench/t11_137_7_probe
self_containment_repair: probe self_contained=16 unbound=17
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=17 repairable=16 repaired=0 pending_after=33 strict_headline="253 self-contained accepted + 33 pending repair" headline_updated=false
cap.sh: group=1411772 rc=0 sampled_group_peak_rss_kb=196184 max_process_vmhwm_kb=182828 elapsed_s=8.976
```

The 16 byte-order rows emit self-contained answers under the bounded probe
while the other 17 rows remain unbound. No repair evidence was applied and no
coverage/admission ledger or observation was changed; the honest strict
headline stays `253 self-contained accepted + 33 pending repair` (286 official
accepted). No claim of 262/269 is made.

## 5. Part 4 — authorised 286-task emission-census refresh

`research/receipts/t11_137_7_measurements/tasks.txt` lists the 286 accepted
tasks from `research/axis-a/coverage.csv` in file order (unique). The debug
emitters were rebuilt first (`free -g`: available 93 GiB;
`cargo build --offline -j1 --bin emit --bin emit_x86 --bin emission_census`,
rc=0; log `emitter_build.out`).

Census command and verbatim header/tail (`part4/census_run.out`):

```text
$ tools/cap.sh --timeout 3600 16G -- target/debug/emission_census --tasks-file research/receipts/t11_137_7_measurements/tasks.txt --audit research/receipts/xcii329-accepted-identity-audit.json --out research/axis-a/current-emission.csv --spent-manifest .bench/xcii39/spent-union.json --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json
cap.sh: preflight memory available_gb=91 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
wrote research/axis-a/current-emission.csv rows=286
compiler_revision ff065f88fafa0df4525535e44a15418679c4f013
emitter_source_sha256 f82990ba556554023205f5d91d1fe658dd63a21c26283e54b3b42f3ae9d70414
...
cap.sh: group=1417502 rc=0 sampled_group_peak_rss_kb=369564 max_process_vmhwm_kb=192020 elapsed_s=326.462
CENSUS_RC=0
```

Before/after (`part4/census_before.txt`, `part4/census_after.txt`):

```text
before_sha256=3d5f5a41b112ba41c25c8afb26b66d75255e81ee707e1eea8db37b8113e61d5e
before_lines=287
matches_yes=240
matches_no=46
after_sha256=b1bfce00274e4c2d65b8e92b3622e25f00e22ba0b06a2a3bb5260145e799d99b
after_lines=287
matches_yes=146
matches_no=140
```

The same 286 tasks are present. The census writes rows sorted by task; the
before file's input order differed. Keyed by task, the per-row transition counts
are `no->no 46`, `yes->no 94`, `yes->yes 146`. Column changes: `emitted_sha256`
94, `matches` 94, `command` 7, `compiler_revision` 286, `emitter_sha256` 286,
`emitter_bytes_sha256` 286, `emitter_source_sha256` 286, `audit_sha256` 0,
`task` 0, `emission_path` 0. The seven command-changed tasks are
`arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`,
`x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT`,
`x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT`,
`x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`,
`x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`,
`x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`, and
`x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`.

The 94 `yes->no` rows are the authorised re-emission result: the current
emitter output now includes the additional inlined `tools/bridge.ml` section
(for example `arm.bignum_add_p25519` emits `5a06efb5…`, 210,181 bytes, against
the recorded audit answer `990ef100…`, 178,827 bytes) and the census compares
the current debug emitter output to the recorded audit answer.

### 5.1 Native chain and fixture refresh

The first chain attempt stopped at `research_dashboard` with
`ERROR: current-emission.csv matches disagree with evidence-dimensions
currently_reproducible` (rc=2) because the evidence-dimensions production write
refused a stale audit engine binding (`audit engine_sha256=ef6da6f5…` versus
current `80751751…`). This was resolved natively with
`target/debug/evidence_dimensions --refresh-emission research/axis-a/evidence-dimensions.csv`
(`refreshed research/axis-a/evidence-dimensions.csv rows 286 changed 94
emitter_source_sha256 f82990ba…`, new sha256
`7880345500b47abc496b9960ce1b904fd6edcb72c7e270d135b779c7a91f6927`). The full
32-command chain then ran with every command `RC=0` (`chain.log`), including
`clean_provenance_status --write`, `math_dependency_metrics --write`,
`pending_repair_ledger --write`, `self_containment_repair --write`,
`research_dashboard`, `doctrine_progress`, `coverage_frontier`,
`coverage_frontier_metamorphic --write`, `rate_confidence_report --write`,
`answer_self_containment --write`, `marginal_cost`, `lifecycle_perf_receipt`,
the repeated coverage/metamorphic/math/dashboard passes,
`performance_ambitions_report`, `t11_128 doctrine-laws --write-baseline`,
`todo_index`, `port_inventory/port_acceptance/port_parity --write`,
`research_scheduler --write-derived-aggregates`, the main memory-ledger
build/validate/check/adjudicate passes, and the xcii708/xcii713 report writes.

Fixtures requiring native refresh after the census:

| target | sha256 | note |
|---|---|---|
| `tests/fixtures/t11_131_2b/generation_ed.csv` | `4d756fcd58ece5b7969d736c73843107dd1c82be42189df1987facc8864744b6` | mirrored byte-identically to manifest source `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv`; 287 lines, schema unchanged |
| `tests/fixtures/t11_131_2b/generation_keys.csv` | `10d3b9938b55da908be4db42b5eb078f5745e840d92569e217fc0f157da9046c` | native `--historical-audit` keys output |
| `tests/fixtures/t11_131_2b/generation_stdout.txt` | `4e5ab219ed0807a415ec027f979ca7d9959dde18c3f3db39546302c42eac73aa` | native `--historical-audit` stdout (now `policy_differences 14 rows 21 negative-preservation`) |
| `tests/fixtures/t11_131_2b/cli/check_emission.out` | `2f0d46f4c1a7b966d191b32699af43cdf38be4c15cbed289be2f0e15846d8219` | native `--check-emission` output; rc=1 and empty stderr retained |
| `tests/fixtures/t11_131_2b/cli/verify_auth_csv.out` | `b976b2ed4c2d37453b618f8a0eabaf841d8add8a65a3634e74e041bc097b5e95` | native `--verify-authenticity research/axis-a/evidence-keys.csv` output after the census moved 94 emitted certificates |
| `tests/fixtures/t11_131_2b/neg/dims_mutated.csv` | `031e0956e7fe115d36ccdbb6a1ae2683a81dcf6155210ff67df4efd29c5672c0` | current `evidence-dimensions.csv` with the same single-cell negative control (first row `currently_admissible` yes to no) |
| `tests/fixtures/t11_131_2b/neg_expected/policy_mutated.out` | `516ac04c066df921c34ab1cb2487576d36c84c7039240f7c13cad4d5f808cf04` | native `--check-dimensions` output for the regenerated negative control; `policy_regressions 1`, rc=1 |

`research/fixture-refresh-manifest.json` keeps 12 entries and the original
citation `246e1c006ed785c844abd6b7935b4fbef1a7ac67`, updating only the
`generation_ed.csv` reason with an accurate sentence naming T11.137.7 and the
new digest. `fixture_refresh --root . --apply` reported
`applied entries=12 updated=1 unchanged=11` and `--check` reported
`OK entries=12`.

`research/CLAIMS.md` also needed its prose reproducibility row updated from the
pre-census `240 yes / 46 no` statement to the refreshed
`146 yes / 140 no / 0 unknown`, matching the generated metrics block; the
historical 255-row sweep text was left untouched. `research_dashboard --root . --check`
then reported OK.

## 6. Validation and checks

Targeted tests (all capped, one at a time; outputs under
`research/receipts/t11_137_7_measurements/tests/`):

```text
evidence_lifecycle                             26 passed; 0 failed
t11_137_1_seven_atom_cancellation              3 passed; 0 failed
t11_137_7_semantics_model_allowlist            4 passed; 0 failed
t11_139_admission_lifecycle                    9 passed; 0 failed
t11_131_5_governance_tools                     10 passed; 0 failed
t11_131_2b_evidence_dimensions                 12 passed; 0 failed
t11_131_7h_experiments_batch3                  11 passed; 0 failed
t11_131_6a_corpus_sealed_tools                 22 passed; 0 failed
t11_131_3_measurement_tools                    13 passed; 0 failed
t11_131_7c_arithmetic_lattice_policy_tools     9 passed; 0 failed
t11_131_7d_cache_prediction_snapshot_report_tools 10 passed; 0 failed
t11_120_dev_row_freeze_census                  5 passed; 0 failed
t11_136_7_fixture_refresh                      4 passed; 0 failed
t11_128_doctrine_laws                          4 passed; 0 failed
t11_139_semantic_coverage_metrics              3 passed; 0 failed
t11_134_receipt_lint                           2 passed; 0 failed
tools_emit                                     18 passed; 0 failed
t11_134_14_branch_elim                         6 passed; 0 failed
t11_137_2_carry_s36_contradiction              3 passed; 0 failed
t11_137_2_carry_s36_simulation                 1 passed; 0 failed
t11_137_2_modular_closure_solve                5 passed; 0 failed
t11_137_2_plan_only_output_write_gate          10 passed; 0 failed
t11_137_2_synthetic_bounds                     4 passed; 0 failed
t11_138_conflict_generalisation                5 passed; 0 failed
```

Final checks (verbatim output files under
`research/receipts/t11_137_7_measurements/checks/`):

```text
receipt_lint .                           -> 0 offender(s), 2 corrected receipt(s); RC=0
receipt_lint research/receipts           -> 0 offender(s), 49 corrected receipt(s); RC=0
todo_lint --root .                       -> OK TODO.md=87746 bytes ...; RC=0
todo_index --root . --check              -> OK; RC=0
schema_conformance --root . --json       -> breaking_changes 0, errors []; RC=0
fixture_refresh --root . --check         -> OK entries=12; RC=0
semantic_coverage_metrics --root . --check -> OK accepted=286 strict_self_contained=253; RC=0
coverage_frontier_metamorphic --root . --check -> OK development_identical=True protected_changed=True privacy=True; RC=0
research_dashboard --root . --check      -> OK (accepted=286/898, unsupported=612); RC=0
freeze_sealed_engine --verify            -> verify=ok; RC=0
frozen_artifact verify --manifest research/sealed/frozen.json -> verify=ok artifacts=2; RC=0
math_dependency_metrics --root . --check -> OK L_math=3.530864; RC=0
port_inventory --root . --check          -> PORT_INVENTORY_CHECK_OK files=322 bytes=9163054; RC=0
port_acceptance --root . --check         -> PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0; RC=0
port_parity --root . --check             -> PORT_PARITY_CHECK_OK rows=322 byte_identical=58; RC=0
experiment_xcii708_report --check        -> report: OK; RC=0
experiment_xcii713_report --check        -> check=ok demo_sha256=736d355a…; RC=0
t11_127 construction-boundary --root . --check -> OK primitives=11 frozen=11 recorded_violations=2; RC=0
decision_0036_audit --root . --check --git-check -> OK modules=45 wired_production=3 ...; RC=0
t11_128 doctrine-laws --root . --check   -> OK laws=6 capabilities=7 checklist_entries=19 todo_items=93 ... problems=0; RC=0
ots_status --root . --check              -> listing with pending blocks; RC=0
oracle_parity --verify-freeze --root .   -> ORACLE_FREEZE_OK ...; RC=0
```

## 7. Honest limits and notes

- The strict self-containment count did not change: 253 self-contained
  accepted plus 33 pending repair over 286 official accepted rows. The probe
  shows 16 byte-order rows emit self-contained answers, but no repair evidence
  was applied and the strict headline is unchanged.
- The allowlist applies only to the locked `base.ml` path when the live tree is
  unreadable (`fs::metadata` fails); a readable live file is still read and
  hashed normally, and any mismatch fails closed. Legacy/historical
  `evidence_metrics.rs` and `re_adjudicate.rs` `semantics-model-missing` paths
  were left untouched as recorded above.
- The census refresh legitimately moved 94 rows from `matches=yes` to
  `matches=no` because the current emitter output includes the additional
  inlined `tools/bridge.ml` section; the kernel validity of stored admitted
  answers is unchanged.
- During an earlier shell edit command an accidental interpreter version probe
  (`python3 --version`) printed `Python 3.14.10`; no interpreter was used for
  analysis, editing, building, or measurement in this task.
- This task performed no git write operations (no commit, push, branch, or
  checkout).

## 8. Final derived digests and tree summary

Final key digests (also stored in
`research/receipts/t11_137_7_measurements/final/key_digests.txt`):

```text
41d6baa7798f098d9ccdfc43924d89dfcb29cd005514c36113f9db3466a733e6  research/axis-a/marginal-cost.json
f042b9506613e44d24d1cbae9a1e8926fc6578515f77783e87a3f786faaefa09  research/axis-a/lifecycle-perf-receipt.json
fa270a01c7560583d47b199158641664e30fdb3b14a0251141695bfba7bcf27d  research/axis-a/performance-ambitions.json
174237f85d5e99c52a8a27929be087ee7c6e88a68e77888dad1e70f1f3230e2c  research/axis-a/mathematical-memory-ledger.json
7e2d6457129b3451458d6c1e09dc72e7a2b054a6eb23d7f6cc3dd56d4843b107  research/fixture-refresh-manifest.json
3323dc81b25b5c3fc918d47dad2545393c730e0e4893cf36c0aa25bc12c34a8e  research/CLAIMS.md
698a22ae91c4e16bf2b96198b1371a02626c0c8d8d8c7c89c46bb296ad2c6ce2  TODO.md
```

`TODO.md` is 87,746 bytes. The tree holds 42 tracked modifications plus 12
untracked paths (the new allowlist, the two new tests and the seven-atom
fixture, the new `semantics_model_allowlist.rs`, this receipt and its
measurements directory, the T11.137.6/.8 receipt/measurements and case test,
and the two pre-existing untracked files `Tekmerion 898 proof compiler
roadmap.md` and `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`,
which were not read or modified). No written or modified file exceeds
8,388,608 bytes; the two new emitter `.xz` artifacts are 3,053,420 and
3,078,540 bytes.
