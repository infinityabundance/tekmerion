# T11.131.7h — native Rust port of the remaining `research/experiments` Python batch (batch 3)

Task: T11.131.7h. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Starting HEAD observed was `93be2ec1` (`T11.131.7g: port second experiments batch to Rust`);
the task brief cited `b964c676`, but the checked-out clean tree was `93be2ec1` and was not switched.
The checked-out branch and HEAD were left as found; publishing remains with the orchestrator.
Python was used only as a read-only prototype oracle while recording fixtures and running the existing
`tools/receipt_lint.py`; no committed fixture/test invokes Python at runtime, no `.py` file was added,
edited, or deleted, and no Python runtime is required by the native tools.

## Deliverables

Native Rust modules under `src/tools/` and binaries under `src/bin/`:

- `src/tools/xcii_widened_generator.rs`, `src/tools/xcii691_generate.rs`, `src/tools/xcii692_generate.rs`,
  `src/tools/xcii704_generate.rs`; binaries `experiment_xcii691_generate_cmadd_variants`,
  `experiment_xcii692_generate_cmadd_variants`, `experiment_xcii704_generate_cmadd_variants`.
- `src/tools/xcii_widened_sweep.rs`, `src/tools/xcii691_sweep.rs`, `src/tools/xcii692_sweep.rs`,
  `src/tools/xcii704_sweep.rs`; binaries `experiment_xcii691_run_sweep`,
  `experiment_xcii692_run_sweep`, `experiment_xcii704_run_sweep`.
- `src/tools/montmul_classify.rs`; binaries `experiment_xcii694_classify_montmul_rows`,
  `experiment_xcii712_classify_montmul_rows`.
- `src/tools/xcii695_reports.rs`; binaries `experiment_xcii695_optimisation`,
  `experiment_xcii695_scaling`.
- `src/tools/xcii708_report.rs`; binary `experiment_xcii708_report`.
- `src/tools/xcii710_reports.rs`; binaries `experiment_xcii710_gen_event_trace`,
  `experiment_xcii710_upstream_baseline`.
- `src/tools/xcii713_report.rs`; binary `experiment_xcii713_report`.
- `src/tools/xcii703.rs`; binaries `experiment_xcii703_reemit_variants`,
  `experiment_xcii703_run_sweep`.

Supporting Rust edits:

- `src/tools/mod.rs` declares the new modules.
- `src/tools/dev_corpus_tactics.rs` exposes `power_block`, `digit_block`, `prod_block` as `pub` for reuse.
- `src/tools/py_diff.rs` fixes `unified_diff` to emit the `---`/`+++` headers once per diff (matching Python
  `difflib.unified_diff`), fixing multi-hunk diffs in the widened generator.
- `src/tools/port_inventory.rs` excludes this task's receipt, measurements, test, support, and fixtures
  from the caller scan.
- `src/tools/montmul_classify.rs` prunes any `proofs` directory before listing and never opens `.ml`/proof paths.

Tests and fixtures:

- `tests/t11_131_7h_experiments_batch3.rs` (11 Rust integration tests).
- `tests/t11_131_7h_support/mod.rs`.
- `tests/fixtures/t11_131_7h/` (16 JSON fixtures, 16 files, largest 292,033 bytes; all below 8 MiB).

Inventory updates:

- `research/rust-port-inventory.overrides.json`: all 23 pending scoped files marked `ported` with this receipt;
  `research/rust-port-inventory.json` and `.md` regenerated. Inventory counts: 322 total, 195 ported,
  127 pending (from 150 pending before this batch).

## Parity matrix

| Python prototype | Native Rust | Recorded parity evidence |
|---|---|---|
| `xcii691/generate_cmadd_variants.py` | `xcii_widened_generator.rs` + `xcii691_generate.rs` | `xcii691_generator.json`: constants, frozen/query layout, original objdump layout, pool, fresh assignments, 24 register specs, rewrite refusals, catalogue/forms/13 sound + 7 refused, manual liveness verifications, 13 substitution specs, 103 prior-manifest paths/703 sources, refusal classes. CLI seed/freeze/missing-input refusals match Python. |
| `xcii691/run_sweep.py` | `xcii_widened_sweep.rs` + `xcii691_sweep.rs` | `xcii691_sweep.json`: committed manifest plan/order, parse_output cases, synthetic write-manifest JSON bytes. Freeze refusal matches Python. |
| `xcii691/test_generator.py` | Rust test + fixtures | Assertions ported, including bounded gcc/as assembly of a rewritten `r12` variant (ret_stripped 0x81/span 0x82/exit 0x7f) and reproduction of prior object digest `9b60132d...`. |
| `xcii692/generate_cmadd_variants.py` | widened generator + `xcii692_generate.rs` | `xcii692_generator.json`: all XCII.691 checks plus adapted query (entry pc+2, MAYCHANGE list), invalid-register refusal, adapted layout (`entry_label=2`), duplicate-register rewrite refusal, prior manifests including XCII.691. |
| `xcii692/run_sweep.py` | widened sweep + `xcii692_sweep.rs` | `xcii692_sweep.json`: adapted plan fields, operator order, parse_output, write-manifest bytes, freeze refusal. |
| `xcii692/test_generator.py` | Rust test + fixtures | Assertions ported including statement adaptation and assembly entry_label=2. |
| `xcii694/classify_montmul_rows.py` | `montmul_classify.rs` (`Variant::Xcii694`) | `xcii694_classifier.json`: parse_query_form over all 80 public queries, parse_decoded_plan/classify_refusal/missing_relation_for/shape_key/dev_shape_match_reason over all 80 rows, verdict validators, proof-path guard, synthetic resolution (including pruning a `proofs` dir). Committed v1 invariants/CSV/dev witnesses checked; representative verbatim refusal messages match. |
| `xcii694/test_classifier.py` | Rust test + fixtures | Assertions ported; full live 80-row re-emission not run (see limits). |
| `xcii695/optimisation.py` | `xcii695_reports.rs` | `xcii695_reports.json`: fresh build_report and markdown match Python; `--check` returns OK rc=0. |
| `xcii695/scaling.py` | `xcii695_reports.rs` | Fresh report and markdown match Python; `--check` matches Python's `OUT OF DATE` rc=1 due changed tracked constructor inputs; artifacts untouched. |
| `xcii703/reemit_variants.py` | `xcii703.rs` | `xcii703.json`: freeze_state (volatile git revision normalized), classify_refusal, parse_output cases; CLI frozen-engine refusal rc=2 stderr matches Python byte-for-byte. |
| `xcii703/run_sweep.py` | `xcii703.rs` | freeze_state/parse_output parity; CLI help and empty-root read refusal exercised; real sweep not run (prototype writes `sweep-freeze.json` before the freeze check). |
| `xcii704/generate_cmadd_variants.py` | widened generator + `xcii704_generate.rs` | `xcii704_generator.json`: all helpers/adaptation/prior manifests, assembled variant layout, and seed-6923 selection of 8 distinct prior-disjoint objects via bounded gcc/as. |
| `xcii704/run_sweep.py` | widened sweep + `xcii704_sweep.rs` | `xcii704_sweep.json`: adapted plan, freeze_variants, verify_baseline_704 (temp copy of sealed answer), parse_output, write_manifest_new bytes, missing-manifest refusal. |
| `xcii704/test_generator.py` | Rust test + fixtures | Assertions ported. |
| `xcii708/report.py` | `xcii708_report.rs` | `xcii708_report.json`: fresh report, markdown, and JSON render match Python (arbitrary-size inverse integers preserved); `--check` matches Python MISMATCH rc=1 on stale committed report due current arith inputs. |
| `xcii710/gen_event_trace.py` | `xcii710_reports.rs` | `xcii710.json`: render_ml matches Python for both instances (repo root normalized); loop_select committed check OK sha256 `f5279db7...`; demont write sha256 `2c770d19...`. |
| `xcii710/upstream_baseline.py` | `xcii710_reports.rs` | Synthetic problems fixture matches Python measure/render; full 2622-problem `--check` against committed `upstream-baseline.json` returns OK. |
| `xcii712/classify_montmul_rows.py` | `montmul_classify.rs` (`Variant::Xcii712`) | `xcii712_classifier.json`: same helper parity as XCII.694 across all 80 rows, committed v2 outcome C/scope/distributions, 14 changed rows vs XCII.694, four emitted rows typed and verbatim outputs, accepted production SHA parity when XCII.694 scratch is present. |
| `xcii712/test_classifier.py` | Rust test + fixtures | Assertions ported; full live re-emission not run (see limits). |
| `xcii713/report.py` | `xcii713_report.rs` | `xcii713.json`: build_document/document/markdown, parse_demo fields, fixture binding, tampered/missing-marker refusals match Python; `--check` OK demo sha256 `736d355a...`. |
| `xcii713/test_report.py` | Rust test + fixtures | Assertions ported including README/report reproduce commands. |
| `xcii678/test_classify_reserve.py` | Rust test reusing `classify_reserve.rs` | `xcii678_test.json`: classify_query cases; committed 36-row/3-in-scope/ids/classes invariants; fresh v2 regeneration matches Python fresh sha `33f8ed8c...`; proof-open guard fails closed; no forbidden command strings. |

## Commands and verbatim outputs

`free -g` before builds:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          62          57           0           6          62
Swap:            125         125           0
```

`free -g` before tests:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          63          56           0           6          61
Swap:            125         125           0
```

Scoped build (all 16 new binaries; full log `research/receipts/t11_131_7h-measurements/cargo_build_scoped.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --message-format=short --bin experiment_xcii691_generate_cmadd_variants --bin experiment_xcii692_generate_cmadd_variants --bin experiment_xcii704_generate_cmadd_variants --bin experiment_xcii691_run_sweep --bin experiment_xcii692_run_sweep --bin experiment_xcii704_run_sweep --bin experiment_xcii694_classify_montmul_rows --bin experiment_xcii712_classify_montmul_rows --bin experiment_xcii695_optimisation --bin experiment_xcii695_scaling --bin experiment_xcii708_report --bin experiment_xcii710_gen_event_trace --bin experiment_xcii710_upstream_baseline --bin experiment_xcii713_report --bin experiment_xcii703_reemit_variants --bin experiment_xcii703_run_sweep
    Finished `dev` profile [unoptimized] target(s) in 0.63s
cap.sh: group=2236721 rc=0 sampled_group_peak_rss_kb=1454452 max_process_vmhwm_kb=335140 elapsed_s=0.656
rc=0
```

Full crate `cargo build --offline` under the same 8G cap (full log `cargo_build_full.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline
    Finished `dev` profile [unoptimized] target(s) in 7.95s
cap.sh: group=2237618 rc=0 sampled_group_peak_rss_kb=5524188 max_process_vmhwm_kb=370200 elapsed_s=8.052
rc=0
```

Inventory regeneration and check (full logs in `port_inventory_write.txt` / `port_inventory_check.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo run --offline --quiet --bin port_inventory -- --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=451469 markdown_bytes=50876
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
cap.sh: group=2235715 rc=0 sampled_group_peak_rss_kb=2757492 max_process_vmhwm_kb=2994128 elapsed_s=6.587

$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo run --offline --quiet --bin port_inventory -- --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=451469 markdown_bytes=50876
cap.sh: group=2236335 rc=0 sampled_group_peak_rss_kb=7128 max_process_vmhwm_kb=8448 elapsed_s=1.153
```

New Rust tests (full log `cargo_test_new.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7h_experiments_batch3
test xcii710_event_trace_and_upstream_match_python_fixtures ... ok
test widened_cli_refusals_match_python ... ok
test xcii713_report_and_demo_parsing_match_python_fixture ... ok
test widened_sweep_plan_parse_and_manifest_match_python_fixtures ... ok
test montmul_classifier_helpers_and_committed_outputs_match_python ... ok
test xcii703_reemit_and_sweep_helpers_match_python_fixtures ... ok
test xcii695_reports_match_python_fixtures ... ok
test widened_generator_assembled_variant_layout_and_prior_digest_match_python ... ok
test xcii708_report_matches_python_fixture ... ok
test widened_generator_helpers_match_python_fixtures ... ok
test xcii678_classify_reserve_tests_match_python ... ok
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.39s
```

Existing relevant Rust tests (full log `cargo_test_existing.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7g_experiments_batch2 --test t11_131_7f_experiments_batch --test t11_131_6b_mutation_sealed_tools --test t11_131_0_1_inventory_foundation
     Running tests/t11_131_0_1_inventory_foundation.rs (target/debug/deps/t11_131_0_1_inventory_foundation-434c542dbc75b712)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_131_6b_mutation_sealed_tools.rs (target/debug/deps/t11_131_6b_mutation_sealed_tools-21cf71d3b59efff8)
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
     Running tests/t11_131_7f_experiments_batch.rs (target/debug/deps/t11_131_7f_experiments_batch-c0413001dd8a47d2)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
     Running tests/t11_131_7g_experiments_batch2.rs (target/debug/deps/t11_131_7g_experiments_batch2-16952289c220e3ac)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.78s
```

Full upstream baseline check (log `upstream_baseline_check.txt`; 189.484 s wall time, 43,805,343-byte problems file read-only):

```text
$ tools/cap.sh --timeout 600 8G -- target/debug/experiment_xcii710_upstream_baseline --check
cap.sh: preflight memory available_gb=63 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
upstream_baseline: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii710/upstream-baseline.json
cap.sh: group=2250018 rc=0 sampled_group_peak_rss_kb=289644 max_process_vmhwm_kb=355164 elapsed_s=189.484
rc=0
```

Demo matrix (full verbatim output and exit codes in
`research/receipts/t11_131_7h-measurements/demo_matrix.txt`):

```text
$ target/debug/experiment_xcii695_optimisation --check
optimisation: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/optimisation.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/optimisation.md
[rc=0]

$ target/debug/experiment_xcii695_scaling --check
scaling: OUT OF DATE /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/scaling.json
scaling: OUT OF DATE /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/scaling.md
[rc=1]

$ target/debug/experiment_xcii708_report --check
xcii708 report: MISMATCH research/experiments/xcii708/report.json
xcii708 report: MISMATCH research/experiments/xcii708/report.md
[rc=1]

$ target/debug/experiment_xcii710_gen_event_trace --instance research/experiments/xcii710/instance_loop_select.json --out research/experiments/xcii710/loop_select_ct.ml --check
gen_event_trace: OK research/experiments/xcii710/loop_select_ct.ml sha256=f5279db7edc9cfb5be82cfb9672ee5612793f784d06c91fdba3bea6e23bd3693
[rc=0]

$ target/debug/experiment_xcii710_gen_event_trace --instance research/experiments/xcii710/instance_demont_n4.json --out .bench/t11_131_7h/demo_demont.ml
gen_event_trace: wrote .bench/t11_131_7h/demo_demont.ml sha256=2c770d197e90a67e680f134546b9719fb509cc07371af550887a5b97993f6e52
[rc=0]

$ sha256sum .bench/t11_131_7h/demo_demont.ml
2c770d197e90a67e680f134546b9719fb509cc07371af550887a5b97993f6e52  .bench/t11_131_7h/demo_demont.ml

$ target/debug/experiment_xcii713_report --check
report.py: check=ok demo_sha256=736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44
[rc=0]

$ target/debug/experiment_xcii703_reemit_variants
reemit: frozen engine does not match research/sealed/frozen.json
{
  "frozen_json": "research/sealed/frozen.json",
  "frozen_json_sha256": "cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6",
  "git_revision": "93be2ec142a746b983c2f6a7d2a9ce40bd9d149a",
  "checks": [
    {
      "label": "emit",
      "path": "target/release/emit",
      "expected_sha256": "70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f",
      "live_sha256": "70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f",
      "expected_bytes": 6174872,
      "live_bytes": 6174872,
      "match": true
    },
    {
      "label": "emit_x86",
      "path": "target/release/emit_x86",
      "expected_sha256": "80f7a098dafdd687d13693207f61412f0db94643567c007d61bcaaeaeb30225e",
      "live_sha256": "80f7a098dafdd687d13693207f61412f0db94643567c007d61bcaaeaeb30225e",
      "expected_bytes": 6321592,
      "live_bytes": 6321592,
      "match": true
    },
    {
      "label": "Cargo.lock",
      "path": "Cargo.lock",
      "expected_sha256": "781ef65a3df82b5a15f9ab612714d844a743b6d22474e208afc698923a5e8859",
      "live_sha256": "9a4576153e136756264971d3834a2b33d4da7197d48970681017f03909aadcc0",
      "expected_bytes": 2392,
      "live_bytes": 2401,
      "match": false
    }
  ],
  "match": false
}
[rc=2]

$ target/debug/experiment_xcii703_run_sweep --help
usage: run_sweep.py [-h]
[rc=0]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii703_run_sweep
cannot read /mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/research/experiments/xcii703/reemit-manifest.json: No such file or directory (os error 2)
[rc=1]

$ target/debug/experiment_xcii694_classify_montmul_rows --help
usage: classify_montmul_rows.py [-h] [--check]
[rc=0]

$ target/debug/experiment_xcii694_classify_montmul_rows --bogus
classify_montmul_rows.py: error: unrecognized arguments: --bogus
[rc=2]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii694_classify_montmul_rows
/mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/.bench/problems.json: No such file or directory (os error 2)
[rc=1]

$ target/debug/experiment_xcii712_classify_montmul_rows --help
usage: classify_montmul_rows.py [-h] [--check]
[rc=0]

$ target/debug/experiment_xcii691_generate_cmadd_variants --seed-register 999 --out-root .bench/t11_131_7h/demo/out691
generate_cmadd_variants: seed override is not supported for the frozen XCII.691 population (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii692_generate_cmadd_variants --seed-register 999 --out-root .bench/t11_131_7h/demo/out692
generate_cmadd_variants: seed override is not supported for the frozen XCII.692 population (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii704_generate_cmadd_variants --seed-register 999 --out-root .bench/t11_131_7h/demo/out704
generate_cmadd_variants: seed override is not supported for the frozen XCII.704 population (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii691_generate_cmadd_variants --out-root .bench/t11_131_7h/demo/out691f
generate_cmadd_variants: research/sealed/frozen.json sha256 cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6 differs from the frozen digest 2d85ce5e4afdabfe08062eaab84b2115b2891da899d29b8481d86866aaec9472 (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii692_generate_cmadd_variants --out-root .bench/t11_131_7h/demo/out692f
generate_cmadd_variants: research/sealed/frozen.json sha256 cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6 differs from the frozen digest 420c538d321763b9046a969223902787b0227e26d3cdb1128d7cfef18f755c08 (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii704_generate_cmadd_variants --out-root .bench/t11_131_7h/demo/out704f
generate_cmadd_variants: research/sealed/frozen.json sha256 cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6 differs from the frozen digest 144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d (refusing; nothing is fetched)
[rc=2]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii691_generate_cmadd_variants
generate_cmadd_variants: missing input original cmadd source: /mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/.bench/s2n-bignum/x86/generic/bignum_cmadd.S (refusing; nothing is fetched)
[rc=2]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii692_generate_cmadd_variants
generate_cmadd_variants: missing input original cmadd source: /mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/.bench/s2n-bignum/x86/generic/bignum_cmadd.S (refusing; nothing is fetched)
[rc=2]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii704_generate_cmadd_variants
generate_cmadd_variants: missing input original cmadd source: /mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/.bench/s2n-bignum/x86/generic/bignum_cmadd.S (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii691_run_sweep
sweep: ledger=.bench/t11_131_7h/ledger_xcii691.jsonl records_before=0
generate_cmadd_variants: research/sealed/frozen.json sha256 cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6 differs from the frozen digest 2d85ce5e4afdabfe08062eaab84b2115b2891da899d29b8481d86866aaec9472 (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii692_run_sweep
sweep: ledger=.bench/t11_131_7h/ledger_xcii692.jsonl records_before=0
generate_cmadd_variants: research/sealed/frozen.json sha256 cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6 differs from the frozen digest 420c538d321763b9046a969223902787b0227e26d3cdb1128d7cfef18f755c08 (refusing; nothing is fetched)
[rc=2]

$ target/debug/experiment_xcii704_run_sweep
sweep: ledger=.bench/xcii704/sessions.jsonl records_before=34
generate_cmadd_variants: research/sealed/frozen.json sha256 cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6 differs from the frozen digest 144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d (refusing; nothing is fetched)
[rc=2]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii704_run_sweep
sweep: missing research/experiments/xcii704/generator-manifest.json
[rc=2]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii691_run_sweep
cannot read /mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/research/experiments/xcii691/generator-manifest.json: No such file or directory (os error 2)
[rc=1]

$ /mnt/1tb_kingston/Tekmerion/target/debug/experiment_xcii692_run_sweep
cannot read /mnt/1tb_kingston/Tekmerion/.bench/t11_131_7h/empty_demo/research/experiments/xcii692/generator-manifest.json: No such file or directory (os error 2)
[rc=1]

$ target/debug/xcii678_classify_reserve --reserve research/axis-a/sealed-reserve-v2.json --record-reserve-path research/axis-a/sealed-reserve.json
counts total=36 in_scope=3 out_of_scope=33
class constant_multiply_mod count=2
class curve_group_point_scalar count=16
class fixed_width_x86_demont_inverse_mod count=3
class forward_montgomery_conversion count=3
class modular_inverse count=1
class post_quantum_mldsa count=3
class post_quantum_mlkem count=7
class variable_length_montgomery_reduction count=1
in_scope_ids_sorted x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT,x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT,x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT
selected_ids x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT,x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT,x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT
classification_sha256 33f8ed8cfc8b0c2716733809ada2c453c2ef59760d4f1ae50ac88574f549a134
[rc=0]
```

`git diff --stat`:

```text
 research/rust-port-inventory.json           | 241 +++++++++++++++-------------
 research/rust-port-inventory.md             |  82 +++++-----
 research/rust-port-inventory.overrides.json | 117 +++++++++++++-
 src/tools/dev_corpus_tactics.rs             |   6 +-
 src/tools/mod.rs                            |  14 ++
 src/tools/port_inventory.rs                 |   5 +
 src/tools/py_diff.rs                        |   8 +-
 7 files changed, 315 insertions(+), 158 deletions(-)
```

Protected/read-only checks:

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ git diff --stat -- TODO.md research/todo-* research/axis-a/frozen-sealed-evidence.md research/decisions tools/bridge*.ml research/experiments
(empty output; no tracked protected file changed)
$ git ls-files --others --exclude-standard '*.py'
(empty output; no new Python file)
```

No fixture or measurement blob is at or above 8,388,608 bytes; the largest is
`tests/fixtures/t11_131_7h/xcii712_classifier.json` at 292,033 bytes (size listing in
`fixture_sizes.txt`).

`python3 tools/receipt_lint.py` output is recorded in `receipt_lint.txt` after this receipt is written.

## Honest limits and next step

- Full live generator emission for XCII.691/692/704 was not run: `research/sealed/frozen.json` currently has
  sha256 `cdaae286...` while the committed manifests freeze `2d85...`, `420c...`, `144f...`; Python and Rust both
  refuse rc=2 with identical stderr before emission. The bounded gcc/as assembly checks and Python-recorded
  helper/spec/manifest fixtures cover the pre-emission logic.
- Full live 80-row classifier re-emission was not run in tests or demos: committed `classification.json`/`.csv`
  outputs predate the current emitter binary digests, and a full run reads the 43 MB `.bench/problems.json`,
  invokes up to 102 emitter processes and writes `.bench/xcii694`/`.bench/xcii712` scratch. All pure
  parsing/classification/validation/resolution/guard logic and every committed row invariant were compared
  instead. `xcii694`/`xcii712` `--check` remains available for a capped run once the expected-output staleness
  is adjudicated.
- Current committed `xcii708/report.json|md` and `xcii695/scaling.json|md` are stale versus current tracked
  inputs (`arith_boundary` refusal/count drift and changed constructor-width inputs). Rust matches fresh Python
  exactly and matches Python's `--check` mismatch/exit status; no artifact was rewritten.
- `xcii678` committed `reserve-classification.json` sha `f7944020...` predates the current `coverage.csv` sha
  `200b4406...`; both Python and Rust fresh regeneration produce `33f8ed8c...`. Artifacts were left untouched.
- `xcii703/run_sweep` real kernel sweep was not exercised because the prototype writes `research/experiments/xcii703/sweep-freeze.json`
  before its frozen-engine check; only help/empty-root refusals and pure helpers were run.
- Scratch side effect: an earlier version of the generator refusal test invoked the generator binaries with the
  default out-root, which exercised the prototype's documented stale-clean of git-ignored `.bench/xcii691/692/704`
  scratch subdirectories before the frozen check. No tracked or committed artifact/evidence changed (protected
  diff is empty). The three `answer/original.answer` scratch files were restored from an identical copy
  (sha256 `316f7887...`, 249,701 bytes); other regenerated variant scratch under those `.bench` directories is
  not recoverable while the frozen digests mismatch. The committed test now uses library `verify_frozen` and
  temp roots only.
- Next step: orchestrator review/commit of this batch and the inventory; when the frozen engine/manifests are
  reconciled, rerun generator/sweep and `--check` modes opportunistically; proceed to the remaining 127 pending
  Python files in `research/rust-port-inventory.json`.
