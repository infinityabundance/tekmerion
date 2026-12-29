# T11.136.12 — Theory-exploration discovery labelling and real branch combinations

- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `ebd3a22360f5d8694f31e3bae83ffee69bd02ecb`.
- **Date:** 2026-12-28.
- **Scope:** relabel `weighted_carry_telescope` as `generalised_from_constructed_examples` (not discovered), add an honest origin/discovery-loging schema, parse and anti-unify committed real branch dump rows and rows_raw elimination combinations with exact arithmetic and sha256 provenance, log the emergent power-of-2^64 weighting as discovered with a new discovery-log entry, record the HOL replay blocker for kernel-theorem status, update tests/schema, and capture natively generated measurements. Not on the verdict path. No commit/push/branch change. No protected target, sealed outcome, proof directory, `TODO.md`, `README.md`, `CHANGELOG.md`, `research/decisions/**`, coverage/admission ledger or historical receipt was edited (except the sanctioned native T11.118.20 preregistration refresh described below, required because `progress_search.rs` is a frozen source).
- **Measurements:** `research/receipts/t11_136_12_theory_exploration_real_rows_measurements/`.

## Anchors (before and after)

Before (captured at task start; `anchors_before.txt`) and after (same values re-checked after all edits; `anchors_after.txt`):

```text
sha256(research/sealed/frozen.json) = 535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68
sha256(tools/bridge.ml)             = d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e
sha256(tools/bridge_cmul.ml)        = c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27
sha256(tools/bridge_fwd_mont.ml)    = 57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2
sha256(target/release/emit)         = 8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75
sha256(target/release/emit_x86)     = bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f
```

```text
$ ./target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json

$ ./target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

No release binary or bound bridge source changed; no release build was performed.

## Exact changes

- `src/tools/theory_exploration.rs`
  - Added honest origin constants: `ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES = "generalised_from_constructed_examples"`, `ORIGIN_DISCOVERED = "discovered"`, `CONSTRUCTED_SOURCE_KIND = "constructed_fixture"`, `REAL_DUMP_ROW_KIND = "real_dump_row"`, `REAL_COMBINATION_KIND = "real_elimination_combination"`, `CONSTRUCTED_LEMMA_LOG_ID`, `POWER_TWO64_DISCOVERY_LOG_ID = "discovery-0002-power-of-two-64-weighting"`, `HOL_REPLAY_BLOCKER`.
  - `DiscoveryLog` now carries `origin_kind`, `source_provenance` and `kernel_theorem_status`; `validate` requires the honest `origin_kind` vocabulary and `human_proof_leakage=false`; JSON round-trip preserves them.
  - `weighted_carry_telescope` (`discovery-0001-weighted-carry-telescope`) is labelled `origin_kind: "generalised_from_constructed_examples"`; its `origin`, constructor steps, `source_provenance` entries, conjecture statement, `honest_label` and lemma text say "generalised from constructed fixture certificates" and explicitly "not discovered real branch rows". `human_proof_leakage=false` retained.
  - New real-row collector `collect_real_row_corpus(root)` parses all 27 committed real dump files matching `*dump.txt` except the three `free_before_*` memory snapshots, plus 8 committed rows_raw JSON files, using the existing exact dump parser and exact `BigInt` coefficient parsing. Duplicate files are parsed and checked, then deduplicated by sha256 for instance counts. Every source summary records computed path, sha256, program, kind and counts.
  - New real-row anti-unification `anti_unify_real_rows(corpus)` builds exact `linear_row` / coefficient-profile shape terms for 5-term carry-conservation rows and `source_multipliers` / `combined_relation` terms for real elimination combinations, grouped by structural arity, and checks every pattern matches every instance.
  - New exact classifier `signed_power_of_two_64(value)` and `analyze_power_of_two_64(corpus, anti)` deciding emergence only from exact structural predicates; new `build_power_of_two_64_discovery_log(...)` producing `discovery-0002-power-of-two-64-weighting` only when the real-row checks pass.
  - `build_report()` now reports `origin_labelling`, `real_row_corpus`, `real_row_anti_unification`, `power_of_two_64_finding`, `discovery_logs` (constructed log + discovered real-row log when emergent), `hol_replay_blocker`, and updated provenance/limitations. `build_report_with_root(root)` exists for root-injected tests.
  - Doc comments naming the library lemma were corrected to "generalised-from-constructed-examples".
- `src/tools/progress_search.rs`
  - Relabelled the library lemma step origin from `"discovered"` to `generalised_from_constructed_examples`; renamed the measured fields to `generalised_lemma_steps` / `generalised_lemma_fraction_percent_x100` (and totals); error/step/note/doc/limitation text now states the lemma is generalised from constructed examples. Report `library` now carries `lemma_origin_kind` and `lemma_origin_label`; `transfer` reports the real-row corpus programs/instances and states the separate reality scope.
- `src/tools/construction_boundary.rs` and `research/construction-boundary.json`
  - Discovery log of `weighted_carry_telescope` updated with `origin_kind: "generalised_from_constructed_examples"`, honest `origin`, updated constructor-step text and `kernel_theorem_status`; evidence receipt points to this receipt; the construction-boundary taxonomy value `construction_level: "discovered"` is retained per decision 0038 (it is the boundary category for non-primitive capabilities built from frozen primitives), while the origin is explicitly not an empirical discovery claim. Checker now requires non-empty `origin_kind` and tests tamper it.
- `schemas/tekmerion.theory-learning.v1.json`
  - Additive optional properties `origin_labelling`, `real_row_corpus`, `real_row_anti_unification`, `power_of_two_64_finding`, `discovery_logs`, `hol_replay_blocker` with updated description; new required keys were avoided so conformance reports `breaking=0`.
- Tests updated: `tests/t11_127_theory_exploration.rs` (6 tests: relabel/origin/HOL blocker; exact real corpus parse/provenance/counts; real anti-unification and power-of-2^64 discovery log; deterministic schema-valid report), `tests/t11_127_progress_search.rs` (3 tests: generalised-lemma labels/fraction and no constructed-lemma "discovered" step origin), `tests/t11_127_construction_boundary.rs` (5 tests: origin_kind/honest origin/HOL status and missing-origin_kind refusal).
- **Sanctioned native preregistration refresh:** `src/tools/progress_search.rs` is one of the 12 `FROZEN_SOURCES` in `src/tools/cross_family_transfer.rs`. Its relabel changed only that source digest (`a7128b56eb173ac951cfcba7b51231f9e149dcc7593fe10e4130ac5d1acf7c13` -> `c0c1bcbbff5fccd4b96adffe0dd1f1c90ec4106af75adb38ea4924f31d95272f`; `prereg_check_before.txt` shows all other 11 digests matched). The preregistration was refreshed through the sanctioned native path:
  ```text
  target/debug/cross_family_transfer --write-prereg research/receipts/t11_118_20_preregistration.json --fixture-manifest tests/fixtures/t11_118_20/manifest.json
  -> cross_family_transfer: wrote preregistration ... protocol_digest=1a496ada27eaa3a36ec8365aa5f89a0bda7334144e0d9b88c958124092c083a8
  target/debug/cross_family_transfer --check-prereg ... -> cross_family_transfer: preregistration OK
  ```
  Preregistration sha256 `2f9b55c7ebafd48202b713bbc7ece87fc9d4a698f91725072eca6771de3e335c` -> `75c63e9a4abbe831a9aa2cecbfe52f6e4fcea09c98bf939b4a2192414a4e6f63`. The historical measurement `research/receipts/t11_118_20_measurements/measurement.json` (sha256 `3c26ce76c0ca73f6709176dfe929fb1dad46b095d8189891f12915ca0fbb6ffb`) was not overwritten; a fresh native `--run` against the refreshed preregistration was written to `cross_family_transfer_measurement_refreshed_prereg.json` and returned rc=0.

## Real-row corpus table (sources and counts)

Derived from `theory_exploration_report.json` (native output). `dump_rows` and `combinations` are counts parsed from each listed file; `duplicate` rows were parsed/checked but excluded from instance counts by sha256. Canonical dump digests: 17; canonical combination digests: 8; total distinct source digests: 25; documented programs/branch states: 17; duplicate files: 10.

| source path | sha256 | program/branch | dump rows | combinations | role |
|---|---|---|---:|---:|---|
| `research/receipts/t11_126_11-measurements/run11_dump.txt` | `f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0` | branch53_run11 | 305 | 0 | canonical |
| `research/receipts/t11_126_11-measurements/branch19_dump.txt` | `6a46ce3cc2f992810f928ee207ba66a9037332c65200c0991bb7db491b0c519b` | branch19 | 264 | 0 | canonical |
| `research/receipts/t11_135_1-measurements/branch33_dump.txt` | `e757bc418ea2c5ba46608daa242161748eb39d001cb6a24dc0cffb8c768ab8f0` | branch33 | 268 | 0 | canonical |
| `tests/fixtures/t11_131_7i/run7_dump.txt` | `682d10a5cf2957cf55b7d06fe7b7d2f9a3865aad1e42474c221fcc202fe39b78` | run7 | 301 | 0 | canonical |
| `research/receipts/t11_135_1-measurements/t11_136_tomont_p384_run3_default_refusal_dump.txt` | `9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1` | tomont_p384_refusal_depth_limit | 292 | 0 | canonical |
| `research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt` | `9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1` | tomont_p384_refusal_depth_limit | 292 | 0 | duplicate |
| `research/receipts/t11_137_2_root_measurements/root_dump.txt` | `25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c` | root_case_state | 262 | 0 | canonical |
| `research/receipts/t11_138_measurements/baseline_tomont_refusal_dump.txt` | `9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1` | tomont_p384_refusal_depth_limit | 292 | 0 | duplicate |
| `research/receipts/t11_138_frozen_measurements/orphan_tomont_p384_partial_dump.txt` | `63eb8606fe193505c98237f123a0658a96bf8b129f9ede9ca460ce43eaad4630` | orphan_tomont_p384_partial | 387 | 0 | canonical |
| `research/receipts/t11_138_measurements/new_tomont_refusal_dump.txt` | `9a18c9efee8c7ca1c7cde8cc4e81d249d11189f49b2e3d4e270c462b8edb121f` | new_tomont_refusal | 278 | 0 | canonical |
| `research/receipts/t11_138_measurements/root_baseline_dump.txt` | `25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c` | root_case_state | 262 | 0 | duplicate |
| `research/receipts/t11_138_measurements/root_new_dump.txt` | `f53e33f00d2ef21c868087652a88526a75fb303c9c63e32000e8d1b3b7c50428` | root_new | 278 | 0 | canonical |
| `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt` | `d23dea1c489419c6d2284a629350d2934b7df1b22b4472fa709e9b1238fcb827` | tomont_p256_mulx_adcx_amontsqr | 118 | 0 | canonical |
| `research/receipts/t11_138_p384alt_word_congruence_measurements/p256_alt_refusal_dump.txt` | `75b0ba3c67139e4288b5f6d5dce7c0054035dd3a44bd65f3021376865a4404b6` | p256_alt_word_congruence | 151 | 0 | canonical |
| `research/receipts/t11_138_p384alt_word_congruence_measurements/p384_alt_refusal_dump.txt` | `ea439a84ace8151e3822fc05c8f34d043d99aff53015335262b9588332edf974` | p384_alt_word_congruence | 201 | 0 | canonical |
| `research/receipts/t11_138_p384alt_word_congruence_measurements/tomont_p384_refusal_dump.txt` | `a6b165f5dc92ecd9fe463182e0f67a69040bc5b888eafc433a246cd4d438b5d2` | tomont_p384_word_congruence | 523 | 0 | canonical |
| `research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt` | `768517c9f788496c576b6aa99bade28af747817f1c9fd85a1ed2d5c665ab4ef1` | paired_tomont_p384_refusal | 315 | 0 | canonical |
| `research/receipts/t11_138_split_conditions_measurements/tomont_final_dump.txt` | `53d708350e72a59765b5875571b6cd54ccfcdf7f568343470b5866a45448fb49` | tomont_final_split_conditions | 363 | 0 | canonical |
| `research/receipts/t11_138_timeout_measurements/tomont_timeout_dump.txt` | `8a9fef9678a8a9234cbe04d8a7bcefa4f5de6d5154166f0df5460a5df49bd0c2` | tomont_timeout | 333 | 0 | canonical |
| `research/receipts/t11_138_wc_caps_lookahead_pairs_measurements/tomont_p384_full2_w_lt_p_refusal_dump.txt` | `7dc9011101d18ff6a0d99db90c06b322d07baec521be53e9942fa70fbed0dfad` | tomont_p384_w_lt_p_refusal | 523 | 0 | canonical |
| `research/receipts/t11_138_wc_caps_lookahead_pairs_measurements/tomont_p384_w_lt_p_refusal_dump.txt` | `7dc9011101d18ff6a0d99db90c06b322d07baec521be53e9942fa70fbed0dfad` | tomont_p384_w_lt_p_refusal | 523 | 0 | duplicate |
| `tests/fixtures/t11_131_7i/run11_dump.txt` | `f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0` | branch53_run11 | 305 | 0 | duplicate |
| `tests/fixtures/t11_137_2/fwd_refusal_dump.txt` | `9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1` | tomont_p384_refusal_depth_limit | 292 | 0 | duplicate |
| `tests/fixtures/t11_137_2/root_dump.txt` | `25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c` | root_case_state | 262 | 0 | duplicate |
| `tests/fixtures/t11_138/root_new_dump.txt` | `f53e33f00d2ef21c868087652a88526a75fb303c9c63e32000e8d1b3b7c50428` | root_new | 278 | 0 | duplicate |
| `tests/fixtures/t11_138/tomont_refusal_dump.txt` | `768517c9f788496c576b6aa99bade28af747817f1c9fd85a1ed2d5c665ab4ef1` | paired_tomont_p384_refusal | 315 | 0 | duplicate |
| `tests/fixtures/t11_138/tomont_timeout_dump.txt` | `8a9fef9678a8a9234cbe04d8a7bcefa4f5de6d5154166f0df5460a5df49bd0c2` | tomont_timeout | 333 | 0 | duplicate |
| `research/receipts/t11_134_14-measurements/stage_b/run11_rows_raw_round_zero_dump.json` | `e8d9919af20fd726885d00928669a6b0703ca7c3021cb0776abbd278915128eb` | branch53_run11 | 0 | 13 | canonical |
| `research/receipts/t11_134_14-measurements/stage_b/run11_fixture_copy_rows_raw.json` | `0f191b498d16f551ed1922381259903fc56a217dc82480f649bb0fe59d302c43` | branch53_run11 | 0 | 13 | canonical |
| `research/receipts/t11_134_14-measurements/stage_b/run11_rows_raw_domain.json` | `360e28e078cc2f817afc1539536c8a94b2922bdc129286ec8635f70e1cead57b` | branch53_run11 | 0 | 16 | canonical |
| `research/receipts/t11_134_14-measurements/stage_b/run11_rows_raw_fixed_propagation.json` | `41d06b7f676e58b61e151c1b65de50fc1204fcbab19f0c8300b5c151231256a6` | branch53_run11 | 0 | 13 | canonical |
| `research/receipts/t11_134_14-measurements/stage_b/run11_rows_default.json` | `3b58441fe28b745c93930efc4fba916ad1966480389776c7c47ac23e6aa4c8a3` | branch53_run11 | 0 | 4 | canonical |
| `research/receipts/t11_134_14-measurements/stage_b/branch19_rows_raw.json` | `e08e8381ec3c8362c8a74a410f7753458a57bfb7a81a7b37061e518592663e43` | branch19 | 0 | 8 | canonical |
| `research/receipts/t11_134_14-measurements/stage_b/run7_rows_raw.json` | `49f0f75a27ac0ada591cb4e266b6ddb003c5e15d535d3a401d1202c3d6da4e22` | run7 | 0 | 11 | canonical |
| `research/receipts/t11_135_1-measurements/branch33_rows.json` | `c8d20a8a4157222d0941a0a5f3decbdffa632995beb71fb4b55c96fdd30d0324` | branch33 | 0 | 36 | canonical |

Corpus totals (from `theory_exploration_report.json`): 35 listed files (10 marked duplicates), 17 canonical dumps, 8 canonical combination files, 25 distinct source digests, 17 programs/branch states, **5,162 real dump rows**, **114 real elimination combinations**, **5,276 real row instances**, plus **16 constructed fixture certificates** kept separate and labelled `constructed_fixture` / `generalised_from_constructed_examples`. All coefficients were exact integers (`all_terms_exact_integers=true`); no fabricated rows were added. This is well past five documented programs/branch states.

## Real-row anti-unification results

- **Carry-conservation family:** 5-term rows with one coefficient of magnitude 2^64, four of magnitude 1 and constant 0. There are **777** such real rows across **17** distinct dump files/programs. Their normalized row shape anti-unifies to LGG with 6 variables / 18 nodes and keeps the literal coefficient `18446744073709551616 = 2^64` (plus literal `1` and `-1` positions); the coefficient-profile pattern has 1 variable / 9 nodes and also keeps the literal 2^64. 776 of 777 normalize to the exact sorted coefficient sequence `[2^64, 1, -1, -1, -1]`; the remaining one differs only in unit signs and is honestly retained as a variable position in the LGG. `all_match=true`.
- **Real elimination-combination family:** **114** added combinations from **8** rows_raw JSON files across 4 programs (`branch53_run11`, `branch19`, `run7`, `branch33`). Every one of the 114 combinations has **all source-row multipliers equal to signed powers of 2^64**, `(2^64)^k`, observed `k in 0..=3`:
  - multiplier value counts across all source rows: `1`:122, `-1`:19, `18446744073709551616` (2^64):92, `-18446744073709551616`:8, `340282366920938463463374607431768211456` (2^128):46, `6277101735386680763835789423207666416102355444464034512896` (2^192):15.
  - 94 of 114 combinations include a positive-exponent multiplier; 111 of 114 have at least one coefficient that is a positive power of 2^64.
  - LGG multiplier patterns by source-row count (all match): 2 rows: 66 instances, 3 vars/7 nodes; 3 rows: 32 instances, 2 vars/10 nodes; 4 rows: 8 instances, 3 vars/13 nodes; 5 rows: 6 instances, 5 vars/16 nodes; 6 rows: 2 instances, 1 var/19 nodes. Each pattern retains the `signed_power_of_two_64` functor. Combined-relation patterns grouped by combined term count all match.

## Power-of-2^64 finding (discovered)

`power_of_two_64_finding.emerged = true`, `logged_as_discovered = true`, `discovery_log_id = "discovery-0002-power-of-two-64-weighting"`.

- **2492 of 5162** real dump rows carry an exact power-of-2^64 coefficient; 777 five-term carry rows contain a literal 2^64 coefficient; all 114 real combination sources use signed powers `(2^64)^k` with max exponent 3.
- A second discovery-log entry `discovery-0002-power-of-two-64-weighting` is emitted (origin_kind `discovered`, `human_proof_leakage=false`) with **20 concrete real-row/combination provenance certificates** (path + sha256 + row/round/basis locator) and **35 source-provenance entries** (all listed files with path, sha256, kind, program and duplicate-of where applicable). No induction proof or kernel theorem is claimed for the empirical pattern; its induction base/step fields explicitly say not established.
- The existence of this phenomenon is decided dynamically from the exact structural predicates; if the committed rows did not satisfy them the report would record `emerged=false` and `logged_as_discovered=false`. With the committed data above, the tests assert the true outcome.

## Relabel evidence

- Constructed capability `weighted_carry_telescope` remains in the library for reuse measurement (16 constructed fixtures, widths 2..9, base 10, coefficients 1 and 3) but is labelled:
  - `origin_kind = "generalised_from_constructed_examples"` in the lemma discovery log, the report `origin_labelling`, `collection`, `conjecture`, `provenance`, both `discovery_logs` (entry 1) and `research/construction-boundary.json` / `construction_boundary.rs`;
  - `origin` text says "generalised from ... constructed weighted-carry fixture certificates ... not real branch elimination rows";
  - conjecture/lemma statement: "generalised from 16 constructed fixture certificates at widths [2..9] (constructed examples, not discovered real branch rows)";
  - `human_proof_leakage=false` retained (no proof consulted);
  - construction-boundary `construction_level` remains `"discovered"` only as the decision-0038 boundary category for capabilities beyond frozen primitives; the origin label and report note explicitly deny empirical discovery for this capability.
- Progress-search library-lemma steps now carry `origin="generalised_from_constructed_examples"` (no step in any scenario has origin `"discovered"`); report fields are `generalised_lemma_steps` / `generalised_lemma_fraction_percent_x100` (training-enabled total: 6 generalised-lemma steps of 23 total steps, 2608 basis-100; 9/9 scenarios closed, 6 reuses), and limitations/blockers state the lemma is generalised from constructed examples and is not a real-row discovery fraction. `progress_search_report.json` records the real-row corpus (17 programs, 5276 instances) as separate scope.

## HOL replay blocker

Structured report field `hol_replay_blocker` (and `kernel_theorem_status` on both discovery-log entries) records:

- `native_check_is_hol_kernel_theorem = false`;
- `kernel_theorem_claimed = false`;
- `status = "open"`;
- `blocker = "HOL replay of the generic induction schema (base case and symbolic n -> n+1 step) in the HOL Light kernel is the blocker for using the native generic induction check as a kernel theorem"`;
- `full_statement = "not a HOL Light kernel theorem: the native generic base/step induction check is exact symbolic linear algebra in src/tools/theory_exploration.rs, not a kernel theorem; HOL replay of the induction schema is the open blocker for using it as a kernel theorem"`.

The report `conjecture.induction` also carries `native_check_is_hol_kernel_theorem=false` and `hol_replay_blocked=true`. No kernel theorem status is claimed.

## Tests (verbatim)

Targeted suite under the validated reserve policy (`targeted_tests.out`):

```text
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.40s
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p3947935-i12316050.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=69435392 memory.peak_kb=67808 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=3947910 rc=0 sampled_group_peak_rss_kb=52224 max_process_vmhwm_kb=36108 elapsed_s=0.931 rlimit_as=disabled
```

Full no-fail-fast suite under the validated reserve policy (`cargo_test_full_no_fail_fast.out`):

```text
$ tools/cap_rss.sh --timeout 3600 --policy reserve 16G -- env -u TEKMERION_CAP_CGROUP_ONLY -u TEKMERION_CAP_CGROUP_REPO -u TEKMERION_CAP_CGROUP_OWNER_PID CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 cargo test --offline -j1 --no-fail-fast
rc=0
targets_with_summary=577 passed=4775 failed=0 ignored=9
test result: FAILED count=0
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p3760377-i12155839.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=9417031680 memory.peak_kb=9196320 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=3760352 rc=0 sampled_group_peak_rss_kb=3095956 max_process_vmhwm_kb=3045076 elapsed_s=1222.217 rlimit_as=disabled
```

The first full-suite run (before the sanctioned preregistration refresh) had only `t11_118_20_cross_family_transfer` failing on the stale `progress_search.rs` frozen-source digest; after native `--write-prereg`/`--check-prereg`, `t11_118_20_cross_family_transfer` passed 5/0 independently and the final full-suite rerun above is rc=0 with 0 failed.

## Lints, schema conformance, validation

```text
$ ./target/debug/schema_conformance --root .
schema_conformance: ok (109 schema(s), breaking=0, additive=7)
```

`receipt_lint research/receipts` and `receipt_lint .` results after this receipt is written are captured in `receipt_lint_receipts.txt` and `receipt_lint_root.txt` (expected 0 offender(s); existing corrected-receipt acknowledgements are unchanged). `todo_lint --root .` output is in `todo_lint.txt`. Freeze/artifact verification is in `freeze_sealed_verify.txt` / `frozen_artifact_verify.txt` (`verify=ok`, `verify=ok artifacts=2`). Git status and Python-file status are captured in `git_status.txt` and `python_files_status.txt`. Blob sizes and sha256 sums for this receipt's measurement directory are in `blob_sizes.txt` and `sha256sums.txt`; every blob is below 8,388,608 bytes.

## Honest limitations and negative notes

- The real-row corpus is a finite committed corpus (17 canonical dump digests + 8 rows_raw files; 5,276 real instances across 17 documented programs/branch states). That is past the five-program bar, but it is not an unseen population and no cross-program transfer claim is made. The constructed-fixture lemma reuse measurement (16 instances) remains a within-fixture reuse measurement only.
- The power-of-2^64 weighting finding is an exact empirical/structural observation over committed real rows and combinations; it is logged as discovered with provenance, but no width-generic induction proof or HOL kernel theorem is claimed for it. Its discovery log explicitly records induction base/step as not established.
- The generic induction check for the generalised constructed-fixture lemma is exact symbolic algebra in the native Rust checker. It is **not** a HOL Light kernel theorem; HOL replay of the induction schema is the recorded open blocker. No HOL Light or OCaml build/run was performed.
- `research/receipts/t11_118_20_preregistration.json` was refreshed via the sanctioned native `--write-prereg` path solely because `src/tools/progress_search.rs` is a frozen source and its relabel changed that source digest; all other 11 frozen source digests matched. The historical T11.118.20 measurement file was left unchanged, and a fresh native `--run` against the refreshed preregistration was recorded in this task's measurement directory.
- One accidental exploratory `python3 -c` JSON key inspection occurred while reading rows_raw evidence during development; its output was discarded and not used. All reported numbers come from the native Rust reports plus `jq`/shell inspection of committed files; no Python was used to edit, build, test, measure or verify, and no `.py` file was created/edited/renamed/deleted.
- No commit/push/branch change was performed; `TODO.md` was not edited and T11.136.12 was not marked archived.
