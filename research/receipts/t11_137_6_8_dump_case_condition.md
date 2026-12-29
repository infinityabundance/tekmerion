# T11.137.6 / T11.137.8 — branch case condition in live bridge dumps

## 1. Scope and anchors

The live forward-Montgomery bridge dump now records the active branch case
assumptions so a branch dump cannot be mistaken for the root state. The
change is confined to the diagnostic dump writer and the branch solver entry
of `tools/bridge_fwd_mont.ml`, plus tests and the native refreeze ripple.

| file | before | after |
|---|---|---|
| `research/sealed/frozen.json` | `535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68` | `840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107` |
| `tools/bridge_fwd_mont.ml` | `57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2` | `c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83` |
| `tools/bridge.ml` | `d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e` | unchanged |
| `tools/bridge_cmul.ml` | `c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27` | unchanged |
| `target/release/emit` | `8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75` | unchanged |
| `target/release/emit_x86` | `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` | unchanged |

Construction-source closure changed `7c03dd793a6c853fab8092302debd79b83ad9c456fadfc8ec8d72b9bd01a8989`
to `92822331a4af27ae3d7a1ab5af98d74e1cc6d2dce829943e2c9f5f3a96d135eb`
(`construction_source_count=19`; the `tools/bridge_fwd_mont.ml` entry is now
`c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83`, 473511 bytes).

Verification after the ripple:

```text
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
$ target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

## 2. Generic implementation

- Added bounded global `fwd_dump_max_case_atoms = 64` and
  `fwd_dump_case_atoms : (term * string) list ref = ref []` next to the dump
  helpers.
- Added `fwd_dump_case_atoms_of_extra`, which reads each branch assumption
  `("", th)` with conclusion `a = rhs`, parses the integer literal through the
  existing `fwd_cert_int_lit_value`, and stores `(a, fwd_dump_num v)`. The
  extraction is wrapped in `try ... with _ ->` and bounded by
  `fwd_dump_max_case_atoms`; it contains no target, modulus, register or
  atom-name literal.
- `prove_depth extra` populates `fwd_dump_case_atoms` from `extra` at entry, so
  nested `prove_split` recursion (`extra @ [("", eq_th)]`) records the full
  branch case; root calls with empty `extra` yield `case=root`.
- `fwd_close_branch_tac` clears `fwd_dump_case_atoms` on every exit path
  alongside `fwd_branch_condition_atoms` (initial clear, success path and
  exception path).
- `fwd_dump_render` includes case atoms as atom candidates, emits deterministic
  `case <id> <value>` body lines (skipping atoms without an id and stopping at
  the 64-case bound), and appends header tokens `case=root` (empty list) or
  `case=branch` (non-empty list) and `case_conditions=<n>` where `n` counts
  emitted case lines. The header line still starts with `n_atoms=`, so the
  existing parser captures all `key=value` tokens in `parsed.header`; unknown
  body lines are ignored by `parse_dump_text`.
- Solver semantics, split planning and limits are unchanged; dump size remains
  bounded. Existing dumps without the new tokens remain valid.

## 3. Bridge selftest

`tests/bridge_fwd_cert_selftest_driver.ml` gained three generic checks:
branch case lines/header rendering, explicit root marker with zero conditions,
and the bounded case count. Verbatim run
(`research/receipts/t11_137_6_8_dump_case_condition_measurements/selftest.out`):

```text
$ tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=91 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=1283044 rc=0 sampled_group_peak_rss_kb=278776 max_process_vmhwm_kb=320616 elapsed_s=74.671
SELFTEST_RC=0
```

## 4. Native refreeze

```text
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/debug/freeze_sealed_engine --out research/sealed/frozen.json
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=98 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=9184 max_process_vmhwm_kb=17788 elapsed_s=0.117
FREEZE_RC=0
$ target/debug/frozen_artifact store --manifest research/sealed/frozen.json
store=ok stored=2 total_store_bytes=129055316 budget_bytes=20971520
```

Frozen digest moved `535daf1b…` -> `840f5b0f…`; construction-source closure
moved `7c03dd79…` -> `92822331…`; `tools/bridge_fwd_mont.ml` moved
`57bbddf2…` -> `c3cbbd09…` (473511 bytes). Logs are in
`research/receipts/t11_137_6_8_dump_case_condition_measurements/refreeze/`
and `anchors_after.txt`.

## 5. Native ripple

1. `target/debug/template_provenance --root . --refresh-evidence research/sealed/frozen.json`
   refreshed the evidence digest in seven construction records and regenerated
   `research/axis-a/construction-records/hand-choices.csv`;
   `--write` wrote the four template-provenance documents (bytes
   204868/114064/884524/166350, records updated=0). Logs:
   `refreeze/template_provenance_refresh.out`, `refreeze/template_provenance_write.out`.
   New digests:
   - `hand-choices.csv` `72c4dc9421695d0bf288663a9a256d1890f04b3e0684007944994f9ce89e7055`
   - `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json` `18dbb0e96ad82685cd195bb81f6cb880e0d63e25ad963f93a79d28eafd9e18b3`
   - `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json` `0b432d3b51a40e00ec6bde77fb57f5738ae8465c6fb65ed26992d9494dc0d231`
   - `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT.construction.json` `7cee4021925721c903c17674424917faf702cbd8c3b5f201021a7f43f32e3678`
   - `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json` `0b11695247bc511cf2f3bdf6232b1a05344245a9f69fc4e7bc0109440d929634`
   - `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json` `755e8ba806328522cb23a3af8f0e37e23ef8b0caa6d6a70fabbe030e1a22ad73`
   - `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT.construction.json` `f7441332f9eff6dee6f685e9173552208f93a605f5a9551ee264be77a020857b`
   - `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT.construction.json` `049f0a625e08b104741e01d8179f6a1ea6cd5a7264e971aaa8ed4e2788f99626`
   - template-provenance documents: `template-provenance.json`
     `94cb657fd1bb19625a83df4531918d195865221b22efa3505b3475dac9c4bc36`,
     `template-provenance.md` `fdab4e5c…`, `template-provenance-rows.json`
     `2263813c…`, `template-provenance-rows.md` `a5e25d12…`.
2. Freeze-state fixtures updated to the new frozen digest:
   `tests/fixtures/t11_131_7h/xcii703.json`
   `092bdcdf6e5836446145ca3c5a50feebeeac3e763432f57d9552519130b08270`;
   `tests/fixtures/t11_131_7h/cli_refusals.json`
   `232dc78bbf44120d1be844abbf08b6758ee5ab86e95f53047d6c2959bcacfcd5`.
3. `research/receipts/t11_118_18-entrypoint-rehearsal.json` both
   `frozen_sha256` fields updated to `840f5b0f…` (emitter pins unchanged);
   new digest `53cb42a106c2233786693e9e8eb6b00bcff1ed24ec708a0447a045216ecf7ed1`
   (4259 bytes). Native `target/debug/reserve_entrypoint_reachability audit --root .`
   returned rc=0 with `"eligible": 1`, `"protected_targets_probed": false`,
   `"reserve_spend_applied": false` (`refreeze/rehearsal_audit.out`).
4. `target/debug/evidence_dimensions --historical-audit` produced 287 lines
   (286 rows); `generation_keys.csv` remained byte-identical. Seven data rows
   moved because the seven construction-record evidence digests changed while
   the emitter source identity stayed
   `af8536377f96f32e8e6cef5c45aa2b5d92983e71504c8aaaf5bb70dae079f6f0`. New
   fixture `tests/fixtures/t11_131_2b/generation_ed.csv` and mirror
   `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv`
   `6f3ee4d3c32923b661dc5123fb1aa7b784c12c4eb3fa878e1dbeec22c88159f9`
   (709204 bytes). `research/fixture-refresh-manifest.json`
   `651ecd8e9b0c7bf5e2e880d617283870daea32074d3967bf4e68c673a31feb1d`
   (20907 bytes; 12 entries; citation
   `246e1c006ed785c844abd6b7935b4fbef1a7ac67` preserved). Native
   `fixture_refresh --root . --apply` reported
   `applied entries=12 updated=1 unchanged=11` and `--check` reports
   `fixture_refresh: OK entries=12`.
5. `experiment_xcii708_report` and `experiment_xcii713_report` regenerated
   their reports; both `--check` commands pass and their fixtures stayed
   current. `failure_store --root research/failures verify` was unchanged
   (`8b3977c6…`).
6. `semantic_coverage_metrics --root . --write` regenerated
   `research/axis-a/semantic-coverage-metrics.json`
   `daeb4ac935e330a680710cd02d751466bccd674d89d15095289fd4f370799c47`
   and `.md` `086161ba0c0427a045098efec4da2da71e379f2929d0cca3480c412bbcffee22`
   after the first full-suite attempt found the committed report stale
   (`t11_139_semantic_coverage_metrics`); `--check` now passes.
7. Full native chain ran with all commands RC=0 (log `chain.log`):
   clean provenance 286/253, `L_math=3.530864`, pending repair 33, doctrine
   baseline 93 items, todo index total 3689/open 2048/active 93, ports
   322 files/29 ported/58 byte-identical, `memory_ledger build/validate/check/adjudicate`
   `174237f85d5e99c52a8a27929be087ee7c6e88a68e77888dad1e70f1f3230e2c`
   (7932725 bytes), coverage 898/286/612, final coverage/metamorphic/math
   passes RC=0. Fixtures rechecked against native output after the chain:
   memory-ledger (`afab9433…`), performance-ambitions (`fa270a01…`),
   lifecycle (`f042b950…`), generation-ed and failure-store all matched.

## 6. Rust tests and checks

Affected targeted tests (`.../targeted/summary.log`), all zero failures:

```text
tools_freeze 18/0; xcii228_sealed_freeze 5/0; tools_emit 18/0;
t11_131_6a_corpus_sealed_tools 22/0; t11_131_7h_experiments_batch3 11/0;
t11_131_2b_evidence_dimensions 12/0; evidence_lifecycle 26/0;
t11_120_math_dependency_metrics 2/0; t11_121_122_semantics_targets_plan 5/0;
t11_131_3_measurement_tools 13/0; t11_131_7c 9/0; t11_131_7d 10/0;
t11_131_9_port_parity 2/0; t11_127_construction_boundary 5/0;
t11_136_7_fixture_refresh 4/0; t11_128_doctrine_laws 4/0;
t11_139_shared_normal_forms 13/0; t11_139_quotient_envelope_fixtures 4/0;
t11_139_private_x86_fixtures 2/0; t11_139_shld_sbb_fixtures 2/0;
t11_139_25_freeze_completeness 9/0; receipt_lint 11/0;
t11_134_receipt_lint 2/0; t11_137_dump_case_condition 3/0;
t11_131_6f_template_provenance_sealed_reports 5/0;
t11_134_14_branch_elim 6/0; t11_118_20_cross_family_transfer 5/0;
xcii263_generic_strict 9/0
```

Pre-refreeze dump-parser tests also passed: `t11_134_14_branch_elim` 6/0,
`t11_134_14_branch_explain` 6/0, `t11_137_2_synthetic_bounds` 4/0,
`t11_137_2_modular_closure_solve` 5/0, `t11_137_2_carry_s36_contradiction` 3/0,
`t11_137_2_plan_only_output_write_gate` 10/0,
`t11_137_2_carry_s36_simulation` 1/0.

Full no-fail-fast suite (`full_suite.out`), via
`tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast`,
free memory available 96 GiB:

```text
targets=578 passed=4778 failed=0 ignored=9
FULL_RC=0
cap.sh: preflight memory available_gb=96 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=1087873 rc=0 sampled_group_peak_rss_kb=1428508 max_process_vmhwm_kb=1344732 elapsed_s=1181.900
```

The first suite attempt (`full_suite_first_attempt_failed.out`) had one
failure (`derived_metrics_have_honest_provenance_and_committed_report_matches`
in `t11_139_semantic_coverage_metrics`) caused by a stale committed report;
the report was regenerated natively as recorded above and the final suite is
green.

Checks (`checks/*.out`, all RC=0):

```text
receipt_lint .: 0 offender(s), 2 corrected receipt(s)
receipt_lint research/receipts: 0 offender(s), 49 corrected receipt(s)
todo_lint: OK TODO.md=87746 bytes limit=100000
todo_index --check: OK
schema_conformance: ok (109 schema(s), breaking=0, additive=7)
fixture_refresh --check: OK entries=12
semantic_coverage_metrics --check: OK accepted=286 strict_self_contained=253
coverage_frontier_metamorphic --check: OK development_identical=True protected_changed=True privacy=True
research_dashboard --check: OK accepted=286/898 unsupported=612
math_dependency_metrics --check: OK L_math=3.530864
port_inventory --check: PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794
port_acceptance --check: PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0
port_parity --check: PORT_PARITY_CHECK_OK rows=322 byte_identical=58
experiment_xcii708_report --check: report: OK
experiment_xcii713_report --check: check=ok demo_sha256=736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44
```

New test file `tests/t11_137_dump_case_condition.rs` verifies the generic
bounded bridge source (no target/modulus/atom literals, try-with guard, header
tokens), that `branch_elim` accepts appended `case=...`/`case_conditions=...`
header tokens and `case <id> <value>` lines and exposes them in its JSON source
header, that old dumps without the tokens still validate, and that output is
deterministic.

## 7. Changed files and limits

Changed tracked files: `tools/bridge_fwd_mont.ml`,
`tests/bridge_fwd_cert_selftest_driver.ml`, `research/sealed/frozen.json`,
seven `research/axis-a/construction-records/*.construction.json` files plus
`hand-choices.csv`, `research/fixture-refresh-manifest.json`,
`tests/fixtures/t11_131_2b/generation_ed.csv`,
`tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv`,
`tests/fixtures/t11_131_7h/xcii703.json`,
`tests/fixtures/t11_131_7h/cli_refusals.json`,
`research/receipts/t11_118_18-entrypoint-rehearsal.json`, and chain-derived
reports (`clean-provenance-status`, coverage frontier/metamorphic,
doctrine-progress, math-dependency-compression-metrics,
semantic-coverage-metrics). New files: `tests/t11_137_dump_case_condition.rs`,
this receipt and its measurement directory. Changes are present in the working
tree only; git metadata was not modified. Per-file hashes are in
`.../changed_files_sha256.txt`; no changed or added file exceeds 8388608 bytes.

Reproducible command:

```text
cargo test --offline -j1 --test t11_137_dump_case_condition
```

Honest limits:

- The dump now exposes branch split assumptions as `case <id> <value>` lines
  and `case=root|branch` / `case_conditions=<n>` header tokens; values are exact
  rationals parsed from integer literals. At most 64 case lines are emitted.
- `parse_dump_text` intentionally ignores `case` body lines; the offline
  elimination CLI exposes the header tokens in its JSON source header but does
  not consume case values as structured constraints.
- Old dumps without the new tokens remain valid; root dumps explicitly carry
  `case=root case_conditions=0`.
- No new target routine was re-solved or proven in HOL Light by this task; the
  validation is the capped bridge selftest and the Rust test suite.
