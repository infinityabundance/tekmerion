# T11.141.2 first half — native refreeze/ripple and re-timing of the four CMUL constructions plus Montgomery control

- **Date (Coordinated Universal Time, UTC):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch and base commit:** `staging`, base commit `3838fa4e53786de6e39c8d0ac45ddbe48e73e97c`
- **Scope:** first half of T11.141.2 only: verify T11.141.1 evidence, native refreeze and digest ripple, affected tests/light checks, and re-timing of the four CMUL constructions plus the permitted `x86.bignum_tomont_p256` Montgomery development control. No official evaluator run, no admission, no coverage change, no git commit or push.
- **Write set:** native refreeze/ripple outputs under `research/**`; fixture refresh under `tests/fixtures/**`; this receipt and `research/receipts/t11_141_2_retime_refreeze_measurements/**`; scratch under `.bench/t11_141_2/**`. Git writes were left to the orchestrator.
- **Measurements:** `research/receipts/t11_141_2_retime_refreeze_measurements/` (largest file 587,269 bytes; total size 2.8 MiB; every blob below 8,388,608 bytes).

**Abbreviations:** CMUL means constant-multiply-modulo; HOL means Higher Order Logic; OCaml means Objective Caml; CPU means central processing unit; GC means garbage collector; SHA-256 means Secure Hash Algorithm 256-bit; UTC means Coordinated Universal Time; RC means return code; GiB means gibibyte; MiB means mebibyte; KiB means kibibyte; RSS means resident set size; VmHWM means virtual-memory high-water mark; LP means linear program; RHS means right-hand side.

## 1. T11.141.1 evidence verification and preserved bridge sources

Bridge source SHA-256 before and after all work (unchanged by this task):

```text
b3f01a773279bac5aec44a0010ba148f853f95d37221b13984de201bd2de4e3d  tools/bridge.ml
3bbc71e9b0d43b30b3289a8ae24096414f162ef8ac4491aaefb56df2da7b729a  tools/bridge_cmul.ml
e7bd1a5f10ab52eaede8f4ad19724904618e3814604c60b89a607be1ebb55176  tools/bridge_fwd_mont.ml
```

Re-run of the new differential test and one bridge selftest, sequentially under cap (`free -g` available 58 GiB before each):

```text
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 4G -- bash tests/simplex_zero_skip_selftest.sh
RC=0
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=58 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=16528 max_process_vmhwm_kb=4468 elapsed_s=0.435

tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_cert_selftest.sh
RC=0
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)
python_free_launch: discovered_candidates=291 masked_targets=121 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=58 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=244752 max_process_vmhwm_kb=221544 elapsed_s=63.365
```

Logs and RC records: `zero_skip.out`, `zero_skip.err`, `zero_skip.rc`, `zero_skip_free.txt`, `cmul_cert.out`, `cmul_cert.err`, `cmul_cert.rc`, `free_before_cmul_cert.txt` in the measurements directory.

## 2. Native refreeze and verification

Commands and actual outputs:

```text
tools/cap.sh --timeout 300 2G -- target/debug/freeze_sealed_engine --out research/sealed/frozen.json
RC=0
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: preflight memory available_gb=59 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
cap.sh: group=374066 rc=0 sampled_group_peak_rss_kb=7132 max_process_vmhwm_kb=17612 elapsed_s=0.108

target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
RC=0

target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
RC=0
```

Digest and closure transition:

| Field | Before | After |
|---|---|---|
| `research/sealed/frozen.json` SHA-256 | `3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78` | `49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349` |
| `construction_source_closure_sha256` | `c673388eb3dedee1f7c52d3f5206c8964ae530b1fcc684a4ce3729a5da6bd03b` | `eab1e2a658749c3a6f780a0d137a8ce8328f909191ead5cd351f5109e1f18c52` |
| `construction_source_count` | 19 | 19 |
| `dependency_count` | 11 | 11 |
| `target/release/emit` SHA-256 | `8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75` | unchanged |
| `target/release/emit_x86` SHA-256 | `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` | unchanged |

The `frozen.json` diff changes only the closure digest and the `bytes`/`sha256` entries for the three modified bridge sources (`tools/bridge.ml`, `tools/bridge_cmul.ml`, `tools/bridge_fwd_mont.ml`); all 16 other construction sources and the target-identity/ledger/report fields are unchanged (`frozen_diff.txt`, `frozen_fields.json`, `refreeze_before.txt`, `refreeze.out`, `refreeze.cap`, `refreeze.rc`, `refreeze_verify.out`).

## 3. Native digest ripple

All ripple writes were produced by the named native tools. The only non-tool text edits were the written `reason` strings in `research/fixture-refresh-manifest.json` (required by the fixture-refresh manifest schema) and the two digest-pin fixture values in `tests/fixtures/t11_131_7h/{xcii703.json,cli_refusals.json}`, matching the established T11.139 refreeze pattern.

### 3.1 Template provenance

```text
target/debug/template_provenance --root . --refresh-evidence research/sealed/frozen.json
RC=0
template_provenance: refreshed evidence digest in arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT.construction.json
template_provenance: refreshed evidence digest in x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT.construction.json
template_provenance: refreshed evidence research/sealed/frozen.json sha256=49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349
template_provenance: regenerated research/axis-a/construction-records/hand-choices.csv; records updated=8

target/debug/template_provenance --root . --write
RC=0
template_provenance: regenerated research/axis-a/construction-records/hand-choices.csv; records updated=0
template_provenance: wrote research/axis-a/template-provenance.json (204868 bytes), research/axis-a/template-provenance.md (114064 bytes), research/axis-a/template-provenance-rows.json (886767 bytes), research/axis-a/template-provenance-rows.md (166832 bytes); templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=287 rows_matched=110 rows_classified=171 rows_unresolved=6
```

### 3.2 Evidence dimensions and fixture refresh

`target/debug/evidence_dimensions --historical-audit` was run to scratch (`ed_after.csv`, `ed_keys_after.csv`) and compared with the committed historical fixture. Exactly the 8 construction-record rows moved (24 diff lines, 8 rows); `evidence-keys.csv` was byte-identical before/after template refresh. The production `research/axis-a/evidence-dimensions.csv` was not overwritten; the stale 8-row difference is in the `--historical-audit` fixture only, matching the T11.139 ripple pattern.

```text
# scratch comparison before/after template refresh
diff .bench/t11_141_2/ed_test.csv .bench/t11_141_2/ed_after.csv
# 69c69, 149,151c149,151, 216c216, 269,271c269,271 (8 rows)
diff .bench/t11_141_2/ed_keys_test.csv .bench/t11_141_2/ed_keys_after.csv
# empty (0 lines)
```

Fixture refresh manifest kept 12 entries and the `246e1c006ed785c844abd6b7935b4fbef1a7ac67` citation; the `generation_ed.csv` source snapshot was replaced with the native scratch output and the reason appended. Native apply:

```text
target/debug/fixture_refresh --root . --check
RC=1
fixture_refresh: DRIFT target=tests/fixtures/t11_131_2b/generation_ed.csv
fixture_refresh: 1 drifted target(s)

target/debug/fixture_refresh --root . --apply
RC=0
fixture_refresh: updated target=tests/fixtures/t11_131_2b/generation_ed.csv bytes=601483 sha256=8d136c4c4407e6ea72e99acc14d913a4a5d38238dfe61add3738d0844a76fe8f
fixture_refresh: applied entries=12 updated=1 unchanged=11 manifest=./research/fixture-refresh-manifest.json
```

Two fixture digest pins were updated for the new frozen digest: `tests/fixtures/t11_131_7h/xcii703.json` (`frozen_json_sha256`) and `tests/fixtures/t11_131_7h/cli_refusals.json` (three expected refusal stderr strings), exactly as in T11.139 refreeze ripple.

### 3.3 Native derived-report chain

`ripple_chain.sh` ran 26 native commands sequentially, all RC=0 (`ripple_chain.log`):

- `fixture_refresh --root . --check` (12 OK entries)
- `port_inventory --root . --write`
- `port_acceptance --root . --write`
- `port_parity --root . --write`
- `todo_index --root .`
- `clean_provenance_status --root . --write`
- `math_dependency_metrics --root . --write`
- `pending_repair_ledger --root . --write`
- `self_containment_repair --root . --write`
- `research_dashboard --root .`
- `doctrine_progress --root .`
- `coverage_frontier --root .`
- `coverage_frontier_metamorphic --root . --write`
- `rate_confidence_report --write`
- `answer_self_containment --root . --write`
- `marginal_cost --root .`
- `lifecycle_perf_receipt --root .`
- `coverage_frontier --root .`
- `coverage_frontier_metamorphic --root . --write`
- `math_dependency_metrics --root . --write`
- `performance_ambitions_report --root .`
- `experiment_xcii708_report`
- `experiment_xcii713_report`
- final `coverage_frontier`, `coverage_frontier_metamorphic --write`, `math_dependency_metrics --write`

The chain was followed by the two additional native writes required for consistency: `semantic_coverage_metrics --root . --write` (`RC=0`, accepted=287 strict_self_contained=254) and the main memory ledger rebuild from the five committed measurements (`memory_ledger build ...`, `RC=0`, `bytes=7932725`, `sha256=8e1854b5b99957070b51935cc05665722715f94dcba70775a2b829a7bb093445`, followed by `validate`/`check`/`adjudicate` all RC=0).

`lifecycle_perf_receipt` changed because the live `TODO.md` provenance and `marginal_cost` digest moved; consequently the dependent T11.131.3 report and memory-ledger fixtures were regenerated natively and refreshed through `fixture_refresh --apply` with written reasons (7 updated manifest targets: five `memory_ledger` targets and two `performance_ambitions_report` targets) plus direct native refreshes of `tests/fixtures/t11_131_3/lifecycle_perf_receipt/out.{json,md}` and `tests/fixtures/t11_131_3/memory_ledger/adjudicate.stderr` (empty live stderr). Final `fixture_refresh --check` reports `OK entries=12`.

### 3.4 Entry-point rehearsal record

`t11_118_18_entrypoint_reachability` initially failed because the committed rehearsal record pinned the old frozen digest. The native plan-only rehearsal was rerun for both private development witnesses:

```text
tools/cap.sh --timeout 120 2G -- target/debug/reserve_entrypoint_reachability rehearse --root . --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --out .bench/t11_141_2/rehearsal_p384.json
RC=0
cap.sh: group=485588 rc=0 sampled_group_peak_rss_kb=8136 max_process_vmhwm_kb=4576 elapsed_s=0.066

tools/cap.sh --timeout 120 2G -- target/debug/reserve_entrypoint_reachability rehearse --root . --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --arch arm --op tomont --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt --out .bench/t11_141_2/rehearsal_p521.json
RC=0
cap.sh: group=485716 rc=0 sampled_group_peak_rss_kb=8244 max_process_vmhwm_kb=4588 elapsed_s=0.055
```

Both native records report `frozen_sha256=49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349`, `emitter_sha256=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75`, `observed_route=forward-mont`, `returncode=0`. They were merged into `research/receipts/t11_118_18-entrypoint-rehearsal.json`; the diff against the prior file contains only the two `frozen_sha256` fields and the non-deterministic `/tmp/sealed-plan-gate-...` command directories. Native `reserve_entrypoint_reachability audit --root .` reports `eligible=1`, `protected_targets_probed=false`, `reserve_spend_applied=false` (`rehearsal_audit_after.out`).

### 3.5 Pre-existing census staleness

`target/debug/template_provenance --root . --check` returns RC=1 with the pre-existing census error:

```text
template_provenance: CENSUS ERROR current-emission.csv emitter_source_sha256 is stale: recorded=['f82990ba556554023205f5d91d1fe658dd63a21c26283e54b3b42f3ae9d70414'] current=fa7e1ba53cd623f0b90227f94ff5d4229d4bd7dfcc1b33496ec0d9a10f385497
```

The same error was already present in the T11.140 ripple (`research/receipts/t11_140_publication_validation_measurements/ripple/template_provenance_check.out`, then `current=8fe17d…`). It reflects the committed `current-emission.csv` source identity versus the current `src/**/*.rs` tree; `current-emission.csv` is not in the allowed write set and no census re-emission was run. All other light `--check` tools pass.

## 4. Affected Rust targets and light checks

All Rust commands ran sequentially under `tools/cap_cargo.sh --timeout 1800 16G` with `free -g` recorded before each (`free_before_<target>.txt`). Initial failures were repaired by the native ripple steps above and rerun.

| Target | Command | RC | Actual result | Recorded cap line |
|---|---|---:|---|---|
| `tools_freeze` | `cargo test --offline -j1 --test tools_freeze` | 0 | `18 passed; 0 failed` | `cap.sh: group=403661 rc=0 sampled_group_peak_rss_kb=97816 max_process_vmhwm_kb=35980 elapsed_s=2.568` |
| `xcii228_sealed_freeze` | `cargo test --offline -j1 --test xcii228_sealed_freeze` | 0 | `5 passed; 0 failed` | `cap.sh: group=408339 rc=0 sampled_group_peak_rss_kb=83264 max_process_vmhwm_kb=36140 elapsed_s=3.619` |
| `t11_136_7_fixture_refresh` | `cargo test --offline -j1 --test t11_136_7_fixture_refresh` | 0 | `4 passed; 0 failed` | `cap.sh: group=408885 rc=0 sampled_group_peak_rss_kb=35728 max_process_vmhwm_kb=35964 elapsed_s=0.046` |
| `t11_131_6f_template_provenance_sealed_reports` | `cargo test --offline -j1 --test t11_131_6f_template_provenance_sealed_reports` | 0 | `5 passed; 0 failed` | `cap.sh: group=408970 rc=0 sampled_group_peak_rss_kb=191040 max_process_vmhwm_kb=133000 elapsed_s=32.296` |
| `t11_131_6e_mutation_redteam_reserve` | `cargo test --offline -j1 --test t11_131_6e_mutation_redteam_reserve` | 0 | `7 passed; 0 failed` | `cap.sh: group=412609 rc=0 sampled_group_peak_rss_kb=49284 max_process_vmhwm_kb=36304 elapsed_s=1.340` |
| `t11_139_25_freeze_completeness` | `cargo test --offline -j1 --test t11_139_25_freeze_completeness` | 0 | `9 passed; 0 failed` | `cap.sh: group=413208 rc=0 sampled_group_peak_rss_kb=42604 max_process_vmhwm_kb=48608 elapsed_s=0.954` |
| `t11_131_7h_experiments_batch3` | `cargo test --offline -j1 --test t11_131_7h_experiments_batch3` | 0 | `11 passed; 0 failed` | `cap.sh: group=414249 rc=0 sampled_group_peak_rss_kb=98664 max_process_vmhwm_kb=62564 elapsed_s=1.145` |
| `t11_131_2b_evidence_dimensions` | `cargo test --offline -j1 --test t11_131_2b_evidence_dimensions` | 0 | `12 passed; 0 failed` | `cap.sh: group=414743 rc=0 sampled_group_peak_rss_kb=54392 max_process_vmhwm_kb=36148 elapsed_s=2.125` |
| `t11_118_18_entrypoint_reachability` | first run | 101 | `2 passed; 2 failed` (stale rehearsal pin) | `cap.sh: group=415831 rc=101 sampled_group_peak_rss_kb=36084 max_process_vmhwm_kb=36320 elapsed_s=0.058` |
| `t11_118_18_entrypoint_reachability` | rerun after native rehearsal | 0 | `4 passed; 0 failed` | `cap.sh: group=486461 rc=0 sampled_group_peak_rss_kb=27972 max_process_vmhwm_kb=29824 elapsed_s=0.352` |
| `evidence_lifecycle` | `cargo test --offline -j1 --test evidence_lifecycle` | 0 | `26 passed; 0 failed` | `cap.sh: group=415975 rc=0 sampled_group_peak_rss_kb=66804 max_process_vmhwm_kb=36056 elapsed_s=1.114` |
| `t11_131_5_governance_tools` | `cargo test --offline -j1 --test t11_131_5_governance_tools` | 0 | `10 passed; 0 failed` | `cap.sh: group=416502 rc=0 sampled_group_peak_rss_kb=46208 max_process_vmhwm_kb=36000 elapsed_s=1.976` |
| `t11_131_6b_mutation_sealed_tools` | `cargo test --offline -j1 --test t11_131_6b_mutation_sealed_tools` | 0 | `13 passed; 0 failed` | `cap.sh: group=417225 rc=0 sampled_group_peak_rss_kb=35652 max_process_vmhwm_kb=35848 elapsed_s=0.270` |
| `t11_131_8g_python_test_batch` | `cargo test --offline -j1 --test t11_131_8g_python_test_batch` | 0 | `133 passed; 0 failed` | `cap.sh: group=417546 rc=0 sampled_group_peak_rss_kb=417664 max_process_vmhwm_kb=387856 elapsed_s=154.037` |
| `t11_139_semantic_coverage_metrics` | `cargo test --offline -j1 --test t11_139_semantic_coverage_metrics` | 0 | `3 passed; 0 failed` | `cap.sh: group=494751 rc=0 sampled_group_peak_rss_kb=53156 max_process_vmhwm_kb=35972 elapsed_s=0.764` |
| `t11_131_3_measurement_tools` | first run | 101 | `10 passed; 3 failed` (stale lifecycle/memory/performance fixtures) | `cap.sh: group=391207 rc=101 sampled_group_peak_rss_kb=113512 max_process_vmhwm_kb=51120 elapsed_s=18.661` |
| `t11_131_3_measurement_tools` | rerun after native fixture refresh | 0 | `13 passed; 0 failed` | `cap.sh: group=397647 rc=0 sampled_group_peak_rss_kb=112188 max_process_vmhwm_kb=51212 elapsed_s=18.693` |

Light native checks (`light_checks.log`), sequential: 20 returned RC=0 and the only RC=1 is the pre-existing `template_provenance --check` census-staleness error above. Exact outputs include:

```text
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
verify=ok artifacts=2 store=research/sealed/artifacts
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
todo_lint: OK TODO.md=76056 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_index: OK
clean_provenance_status: OK official_accepted=287 strict_self_contained=254 included=1 post_lock_rows=11 excluded=10 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.543210
self_containment_status: OK official_accepted=287 self_contained_accepted=254 pending_repair_unbound=33 strict_headline='254 self-contained accepted + 33 pending repair'
research_dashboard: OK (accepted=287/898, unsupported=611; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
semantic_coverage_metrics: OK accepted=287 strict_self_contained=254
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162800 markdown_bytes=56278
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621498 markdown_bytes=51582
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
doctrine_laws: OK laws=6 capabilities=7 checklist_entries=19 todo_items=79 grandfathered=70 new_declared=9 problems=0
memory_ledger: validate=ok schema=tekmerion.mathematical-memory-ledger/v1 workloads=5
memory_ledger: check=ok sha256=8e1854b5b99957070b51935cc05665722715f94dcba70775a2b829a7bb093445 bytes=7932725
```

## 5. Step 2 — CMUL and Montgomery re-timing under unchanged conditions

### 5.1 Method and anchors

Anchors before capture (`anchors_before_step2.txt`): release `emit` `8e1a911e…`, release `emit_x86` `bbc2eae1…`, frozen digest `49b48df6…`, bridge hashes as in §1. Each tactic was emitted sequentially with `tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/release/emit_x86 --task <TASK> --mode answer --out <tactic>`; all four returned RC=0. Then each capture ran sequentially with the unchanged T11.140.4 driver and caps:

```text
tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task <TASK> --arch x86 --object <OBJECT> --query <QUERY> --tactic <TACTIC> --workdir <WORKDIR> --cap 4G --timeout 900
```

`free -g` available memory before the five captures was 61, 61, 61, 61, and 55 GiB respectively, all above the 12 GiB required by the 3× rule for the 4 GiB cap; every preflight reported `verdict=allow`. No cap or timeout fired.

### 5.2 Target table and results

All four CMUL captures and the Montgomery control reached `===CLOSED===` with goal stack empty; each log contains exactly one `===CLOSED===`, no `===TACTIC EXCEPTION===`, no `===EXTRACTION FAILURE===`, and no `ANSWER_EXCEPTION`. (The driver prints the `===RESIDUAL===` header before its closed-stack test; the semantic status is closed.) No per-call OCaml instrumentation was active: zero-update elimination counters and pivot counts were not re-measured in these production captures (see §6).

| Target | Tactic path | Tactic bytes | Tactic SHA-256 | Status | Inner cap elapsed (s) | Outer cap elapsed (s) | Inner peak RSS (KiB) |
|---|---|---:|---|---|---:|---:|---:|
| `x86.bignum_cmul_p256` | `.bench/t11_141_2/cmul_p256.tactic` | 587,225 | `7c5f81bde8445c436a85f0f1018cfc4a0f2e2de26af55cb2872ef9a9d87e3bba` | `===CLOSED===` | 62.271 | 81.000 | 423,368 |
| `x86.bignum_cmul_p256_alt` | `.bench/t11_141_2/cmul_p256_alt.tactic` | 587,245 | `ba3dd45dcd131577e520fc10671f4049777d62792bc02cabbed2074dbcc7ce69` | `===CLOSED===` | 66.241 | 84.699 | 440,608 |
| `x86.bignum_cmul_p384_alt` | `.bench/t11_141_2/cmul_p384_alt.tactic` | 587,263 | `615d4b2a2dcb2e484c46ea3aff8ccf35c9055badd8acab62ef1694a51d39665a` | `===CLOSED===` | 70.330 | 88.668 | 415,332 |
| `x86.bignum_cmul_p521_alt` | `.bench/t11_141_2/cmul_p521_alt.tactic` (preserved copy `research/receipts/t11_141_2_retime_refreeze_measurements/cmul_p521_alt_emitted.tactic`) | 587,269 | `e130318ad14c7c3adfc2e6ad75593d6ec76f85d2ad82baf86aca472495931953` | `===CLOSED===` | 507.222 | 529.276 | 533,808 |
| `x86.bignum_tomont_p256` (development control) | `.bench/t11_141_2/work_tomont_p256/emitted.tactic` | 858,732 | `11ef71d53c31d3a2177108000c6f95c82574773cd92934738e93ddc1d262bbbf` | `===CLOSED===`, `EMITTED_SUBGOALS=0`, classifier `Residual` | 66.536 | 94.779 | 385,292 |

Exact cap lines:

```text
p256 inner: cap.sh: group=1526 rc=0 sampled_group_peak_rss_kb=423368 max_process_vmhwm_kb=423368 elapsed_s=62.271
p256 outer: cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=735444 max_process_vmhwm_kb=675016 elapsed_s=81.000

p256_alt inner: cap.sh: group=1536 rc=0 sampled_group_peak_rss_kb=440608 max_process_vmhwm_kb=440612 elapsed_s=66.241
p256_alt outer: cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=690980 max_process_vmhwm_kb=674972 elapsed_s=84.699

p384_alt inner: cap.sh: group=1504 rc=0 sampled_group_peak_rss_kb=415332 max_process_vmhwm_kb=415332 elapsed_s=70.330
p384_alt outer: cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=690324 max_process_vmhwm_kb=674192 elapsed_s=88.668

p521_alt inner: cap.sh: group=1752 rc=0 sampled_group_peak_rss_kb=533808 max_process_vmhwm_kb=533808 elapsed_s=507.222
p521_alt outer: cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=734312 max_process_vmhwm_kb=674452 elapsed_s=529.276

tomont_p256 inner: cap.sh: group=2099 rc=0 sampled_group_peak_rss_kb=385292 max_process_vmhwm_kb=385292 elapsed_s=66.536
tomont_p256 outer: cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=949208 max_process_vmhwm_kb=873616 elapsed_s=94.779
```

The Montgomery control used the committed T11.139.21/T11.138 pattern (`capture_emitted_core.sh` re-emitting with `target/release/emit_x86`), object `.bench/objfiles/x86/p256/bignum_tomont_p256.o` (SHA-256 `6aa843ceedbfed8f580e3f0e4ee0de5bc681953e691f70ff4a734e7647dc3908`), query `research/receipts/t11_138_mask_semantics_p256_measurements/query_tomont_p256.txt` (SHA-256 `8db42bbe9622845532a7f09acdf3435e38e7815aa5f35660945754bb0883d38c`), workdir `.bench/t11_141_2/work_tomont_p256`, `--cap 4G --timeout 900`. The outer RC=20 is the driver's documented residual/classified-not-closed convention for a capture with no adjudicator verdict (`CAPTURE_OUTCOME` reports `outcome=Residual`, `subgoals=0`, `verified_close=false`); the HOL kernel itself closed the goal (`===CLOSED===`, `EMITTED_SUBGOALS=0`).

### 5.3 Comparison to T11.140.4 baseline

Baseline figures are the T11.140.4 table (same objects, queries, driver, cap and timeout). Tactic CPU times in T11.140.4 came from the temporary `CMR_STATS` instrumentation; this run did not re-instrument, so only elapsed capture times and peak RSS are compared.

| Target | Baseline inner (s) | New inner (s) | Delta inner (s) | Delta inner (%) | Baseline outer (s) | New outer (s) | Delta outer (%) | Baseline tactic CPU (s) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `x86.bignum_cmul_p256` | 68.682 | 62.271 | -6.411 | -9.3% | 87.892 | 81.000 | -7.8% | 11.467 |
| `x86.bignum_cmul_p256_alt` | 78.390 | 66.241 | -12.149 | -15.5% | 97.760 | 84.699 | -13.4% | 20.791 |
| `x86.bignum_cmul_p384_alt` | 67.255 | 70.330 | +3.075 | +4.6% | 86.482 | 88.668 | +2.5% | 9.247 |
| `x86.bignum_cmul_p521_alt` | 757.496 | 507.222 | -250.274 | -33.0% | 776.593 | 529.276 | -31.8% | 679.296 |

Peak RSS was comparable to baseline: inner sampled peaks changed from 403,864 / 422,412 / 416,932 / 535,252 KiB to 423,368 / 440,608 / 415,332 / 533,808 KiB respectively. The `p384_alt` inner/outer times are within normal run-to-run variation and slightly above baseline; the `p256`, `p256_alt` and `p521_alt` captures improved. No property, target, query, cap or timeout changed. No new admission or coverage row was claimed; `research/axis-a/coverage.csv` was not touched.

### 5.4 p521_alt evaluator timing check and orchestrator input

Emitted answer/tactic for the official-evaluator run:

- Path: `/mnt/1tb_kingston/Tekmerion/.bench/t11_141_2/cmul_p521_alt.tactic`
- Preserved identical copy: `research/receipts/t11_141_2_retime_refreeze_measurements/cmul_p521_alt_emitted.tactic`
- SHA-256: `e130318ad14c7c3adfc2e6ad75593d6ec76f85d2ad82baf86aca472495931953`
- Size: 587,269 bytes
- `===CLOSED===` at capture; inner capture elapsed 507.222 s, outer 529.276 s.

The unchanged official evaluator timeout recorded in T11.140 was 150.000 s (`PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.000 TIMEOUT` in `research/receipts/t11_140_publication_validation_measurements/p521_alt_official_eval_timeout/profile_excerpt.txt`). The new capture elapsed is 507.222 s inner and 529.276 s outer, still far above 150 s even before subtracting target-independent capture overhead. It therefore remains not plausible that the unchanged 150 s official evaluator clears on this run; the orchestrator should decide on the official evaluator run with that honest comparison. The official evaluator was not run by this task.

## 6. Honest limits and compliance

- The captures were deliberately uninstrumented: zero-update elimination counts, pivot counts, per-phase CPU times and per-call OCaml allocation counts were **not** re-measured for these production captures. The only work-reduction counters are the T11.141.1 generated-LP benchmark counters already recorded in `research/receipts/t11_141_1_simplex_zero_skipping.md` §5.2; those are scoped to generated systems and are not presented as capture measurements. Capture elapsed times and peak RSS are the actual measured quantities here.
- The Montgomery control used `capture_emitted_core.sh`; its classifier emitted `Residual`/`verified_close=false` because no adjudicator was supplied for the control, while the kernel output itself reported `===CLOSED===` and `EMITTED_SUBGOALS=0`. No official-evaluator verdict or admission is claimed for it.
- `template_provenance --check` remains RC=1 due to the pre-existing stale `current-emission.csv` emitter-source identity; `current-emission.csv` was not regenerated because it is outside the allowed write set. All other listed light checks returned RC=0.
- `research/axis-a/evidence-dimensions.csv` was not overwritten; only the `--historical-audit` fixture was refreshed through native `fixture_refresh`, matching the T11.139/T11.140 ripple pattern. `git diff --check` reports trailing whitespace only on native CRLF CSV outputs (`hand-choices.csv`, `generation_ed.csv`), which preserve their existing line-ending format; no other whitespace errors were reported.
- One accidental `python3 -V` version check with no used output occurred while inspecting frozen fields; it is logged here once per AGENTS §11 and work continued. No Python script was run for editing, measurement or verification, and no `.py` file was created or edited.
- No `.bench/s2n-bignum/*/proofs` path was read; no protected reserve/held-out target was probed; no sealed evidence other than the native refreeze output was edited; no coverage ledger, observation, TODO, README or CHANGELOG was hand-edited; no git commit or push was performed. The two pre-existing untracked files were left untouched.

## 7. Evidence files

All under `research/receipts/t11_141_2_retime_refreeze_measurements/`:

- Step 1: `zero_skip.*`, `cmul_cert.*`, `*_free.txt`, `refreeze.out`, `refreeze.cap`, `refreeze.rc`, `refreeze_verify.out`, `refreeze_before.txt`, `frozen_fields.json`, `frozen_diff.txt`, `template_provenance_refresh.out`, `template_provenance_write.out`, `fixture_refresh_check_before_apply.out`, `fixture_refresh_apply.out`, `fixture_refresh_check_after_dep.out`, `fixture_refresh_apply_dep.out`, `ripple_chain.log`, `ripple_chain.sh`, `semantic_coverage_metrics_write.out`, `main_memory_ledger_build.out`, `rehearsal_audit_after.out`, `run_targeted_tests.sh`, `targeted_tests_summary.log`, `test_*.out`, `test_*.rc`, `light_checks.log`, `run_light_checks.sh`.
- Step 2: `anchors_before_step2.txt`, `anchors_after_step2.txt`, `emit_*.out`, `emit_*.err`, `capture_*.out`, `capture_*.err`, `console_*.out.gz`, `cmul_p521_alt_emitted.tactic`, `free_before_emit.txt`, `free_before_capture_*.txt`.

Final receipt lint run: `target/debug/receipt_lint research/receipts` returned RC=0 with `receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`; the output is recorded in `receipt_lint_research_receipts.out`.
