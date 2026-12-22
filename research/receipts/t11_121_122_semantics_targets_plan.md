# T11.121.6 / .7 / .9 and T11.122.3 / .6 — semantics census, concrete model, priority ledger, target ladder, existing-host protocol

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `e48ec93f13d6018b92aaf57dc9b32eec692b0890`.
- **Status:** native implementations, tools, tests, reports, decision record and receipt prepared for orchestrator verification and publication; worktree edits are left for the orchestrator to verify and publish.
- **Resource discipline:** all builds/tests ran sequentially under `tools/cap.sh 8G` with `-j1` and `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0`; `free -g` before the build reported 102 GB available (`free_g_before_build.txt`). No `.py` file was created, edited, renamed or deleted (verified empty `git status --porcelain -- '*.py'`); no protected proof/answer path, OCaml WIP, frozen oracle, or proof-consultation log was opened/listed/modified; no new dependencies; evidence blobs are far below 8,388,608 bytes (largest new blob 188,432 bytes).
- **Raw measurements:** `research/receipts/t11_121_122-measurements/`.
- **Receipt lint:** run after this receipt was written; verbatim output is in `research/receipts/t11_121_122-measurements/receipt_lint.txt` and quoted below.

## 1. Files changed / added

Native modules/binaries:
- `src/tools/dev_row_freeze_census.rs` (extended; schema `/2`, `extends: T11.120.7`) — per-row semantic compatibility dimensions, exact reasons, construction-record/sealed-manifest/source inputs, compatibility counts.
- `src/tools/concrete_counterexample.rs` (extended) — straight-line ARM concrete model support for `ldrb`/`strb`, `lsl`/`lsr`, `extr`, `umull`, `cset`/`csetm`, `cneg`/`cinv`, `mvn`, `clz`, shifted add/sub, register-indexed and pre/post-index writeback memory, SP base and logical-not immediate; explicit legacy compile profile for historical XCII.772 reproducibility.
- `src/tools/mutation_harness.rs` (extended) — register/flag effect and flip support needed by the extended concrete model.
- `src/tools/sampled_mutation.rs` (extended) — concrete spec templates `sqr`, `sqrmod`, `half`; explicit legacy evaluation profile used by the historical XCII.772 `build_results`/CLI check; extended profile used by the new coverage tool.
- `src/tools/concrete_model_coverage.rs` + `src/bin/concrete_model_coverage.rs` (new) — before/after supported-set and bounded mutation score report over the committed 48-row XCII.772 sample without opening answer text or protected paths.
- `src/tools/priority_order_ledger.rs` + `src/bin/priority_order_ledger.rs` (new) — deterministic 9-direction + 2-continuous-foundation ledger with evidence-path validation and `--check`.
- `src/tools/memory_efficiency/bench.rs` (extended) — `target_ladder` section with matched-equivalent pairs, 2×/10×/50×/100× rungs, per-mechanism status, matched regression gates, explicit `rust_to_hol_pipeline=not-measured` / no HOL memory claim.
- `src/tools/mod.rs` — module declarations.

Generated reports / schema / protocol:
- `research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json` (and write/check raw outputs).
- `research/receipts/t11_121_122-measurements/concrete_model_coverage.json` and `.md`.
- `research/axis-a/priority-order-ledger.json` and `.md`.
- `schemas/tekmerion.memory-efficiency.v1.json` — additive optional `target_ladder` object; `tests/t11_134_8_support/schema_baseline.json` regenerated with `schema_conformance --write-baseline` (70 schemas, breaking=0).
- `research/receipts/t11_123_measurements/memory_efficiency_report.json` and `.md` — regenerated with determinism check.
- `research/decisions/0037-existing-host-exclusive-continuation-protocol.md` and `research/sealed/reserve3/attempt2/reexecution/continuation-existing-host/plan.json` — existing-host exclusive-budget continuation protocol; XCII.773 evidence preserved separately.
- `TODO.md` — honest progress notes under T11.121.6/.7/.9 and T11.122.3/.6; all checkboxes remain open.
- New test: `tests/t11_121_122_semantics_targets_plan.rs` (5 tests).

## 2. Design and measured results

### T11.121.6 — permanent semantic compatibility census

`dev_row_freeze_census` now records, for every one of the 55 committed dev rows:
`constructible_under_original_specification`, `reproducible_under_original_engine`,
`compatible_with_current_engine`, `independently_checkable`,
`eligible_for_evidence_reuse`, each with `status` and exact `reason`.
Inputs are committed manifests, source/query/object digests, sealed-manifest
entries, committed construction records (when present), and the frozen emitter
in `--plan-only` mode. No `.bench` proof path or answer text is opened.

Actual counts (`dev_row_compatibility_census.json`, `compatibility_counts`):

| dimension | yes | no | unknown |
|---|---:|---:|---:|
| constructible under original specification | 55 | 0 | 0 |
| reproducible under original engine | 5 | 0 | 50 |
| compatible with current engine | 44 | 11 | 0 |
| independently checkable | 5 | 0 | 50 |
| eligible for evidence reuse | 5 | 11 | 39 |

The 5 `yes` rows are the 5 committed construction-record rows
(`cmul-real` x86 ×2, `tomont-real` arm ×2/x86 ×1); the other 50 have no
committed original-engine reproduction or independent-verdict record and are
reported `unknown` with exact reasons. Source tampering flips the constructible
dimension to `no` (`source-sha256-mismatch`), and missing/renamed manifests fail
closed (tests).

Raw write:
```text
cap.sh: preflight memory available_gb=100 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
dev_row_freeze_census: wrote research/receipts/t11_121_122-measurements/dev_row_compatibility_census.json bytes=188432 rows=55 reemitted=44 drifted=11 input_drift=0 errors=0 all_rows_reemitted=false
cap.sh: group=108957 rc=0 sampled_group_peak_rss_kb=30924 max_process_vmhwm_kb=4328 elapsed_s=1.533
```
`--check` truthfully fails on the pre-existing 11 drifted rows (same as
T11.120.7): `dev_row_freeze_census: check=FAILED drift rows=55 reemitted=44
drifted=11 input_drift=0 errors=0 all_rows_reemitted=false` (`dev_row_compatibility_census_check.txt`).

### T11.121.7 — expanded concrete semantic model and coverage score table

The ARM straight-line model now accepts `ldrb`, `strb`, `lsl`, `lsr`, `extr`,
`umull`, `cset`, `csetm`, `cneg`, `cinv`, `mvn`, `clz`, shifted add/sub, SP
memory base, register-indexed memory and pre/post-index writeback memory, plus
logical-not immediates (`#~...`), with deterministic tests. Spec derivation adds
`sqr`, `sqrmod` and `half` templates. Unsupported rows remain explicit refusals.

`concrete_model_coverage` over the committed 48-row XCII.772 sample (answers
never opened):

| metric | before (committed XCII.772) | after (current model) |
|---|---:|---:|
| compile-supported rows | 6 | 16 |
| spec-supported rows | 6 | 13 |
| evaluated rows | 6 | 13 |
| refused rows | 42 | 35 |
| mutants generated | 309 | 1681 |
| killed | 293 | 1602 |
| survived | 16 | 79 |
| bounded mutation score | 293/309 | 1602/1681 |

After refusal classes: `unsupported-arch-concrete-model: 27`,
`concrete-model-unsupported: 5` (branch/loop ARM rows: `eq`, `mux`, `odd`,
`optadd`, `pow2`), `no-concrete-spec-oracle: 2` (`bigendian_4`,
`littleendian_6`, both compile-supported), `statement-output-width-not-found: 1`
(`word_ctz`, compile-supported). Newly evaluated rows:
`demont_p256` 89/93, `half_sm2` 38/39, `mul_4_8` 334/350,
`sqr_4_8_alt` 126/129, `sqr_p521_alt` 610/644, `sub_p256` 43/44,
`sub_p384` 69/73 (`concrete_model_coverage.json/.md`).

Raw run:
```text
cap.sh: preflight memory available_gb=102 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
concrete_model_coverage: wrote research/receipts/t11_121_122-measurements/concrete_model_coverage.json
concrete_model_coverage: wrote research/receipts/t11_121_122-measurements/concrete_model_coverage.md
concrete_model_coverage: rows=48 evaluated=13 refused=35 score=1602/1681
cap.sh: group=169401 rc=0 sampled_group_peak_rss_kb=28304 max_process_vmhwm_kb=28304 elapsed_s=23.261
```
The historical XCII.772 sample/results/report and its `sampled_mutation run
--check` remain byte-reproducible through the explicit legacy profile; the new
coverage tool uses the extended profile. `proves_correct` remains false; this
is a bounded concrete oracle, not a proof.

### T11.121.9 — revised priority order and continuous foundations

`priority_order_ledger` emits `research/axis-a/priority-order-ledger.json` and
`.md` mapping all 9 directions plus continuous G3 executable refinement and
independent adjudication to existing tasks, committed evidence paths, or named
blockers. It records the principles `mathematical_verdict_first` and
`resource_failure_is_not_mathematical_failure` (`no_verdict_resource`).
Evidence paths are validated; `--check` passes and missing evidence fails
closed (test). Ledger digest:
`cb4aa54eda288a6ae8b41b4a3e5ab2d4224efa26d5c1c58fed63f4fdf6e563f8`.

```text
priority_order_ledger: OK json=./research/axis-a/priority-order-ledger.json md=./research/axis-a/priority-order-ledger.md directions=9 continuous=2
```

### T11.122.3 — measured bounded-live-state/representation target ladder

`memory_efficiency` report adds `target_ladder` computed from matched-equivalent
pairs in the same report run (no invented baselines): 14 pairs total
(11 peak-memory/byte pairs, 3 representation-only node/bit pairs). Measured
summary: `achieved_2x=12`, `achieved_10x=9`, `achieved_50x=5`,
`achieved_100x=3`. Representative achieved/non-achieved pairs:
- shared DAG vs own expanded tree: 317,279 -> 1,759 bytes, 180.374644× (100×);
- liveness `chain_64` naive vs live: 16,384 -> 512 bytes, 32.000000× (10×);
- liveness `balanced_tree_d6`: 32,512 -> 2,048 bytes, 15.875000× (10×);
- liveness `diamond`: 2,048 -> 1,536 bytes, 1.333333× (not achieved 2×);
- liveness `shared_fanout_8`: 2,560 -> 2,304 bytes, 1.111111× (not achieved 2×);
- compact weighted relationship: 7,574 -> 65 bytes, 116.523076× (100×);
- streaming compact certificate replay: 28,160 -> 360 bytes, 78.222222× (50×);
- shared hash-consed term arena: 107,136 -> 1,113 bytes, 96.258760× (50×);
- existing `Expr::subst` hotspot vs shared substitution: 16,383 -> 25 nodes,
  655.320000× (representation-only, 100×).

Each pair records per-mechanism status, achieved/not-achieved rungs, and a
matched regression gate; `rust_to_hol_pipeline` is `not-measured` on every pair
and `hol_pipeline.measured=false` with `claim="none: no emitted HOL Light/OCaml
proof was measured for these mechanisms"`. No HOL memory improvement is claimed.
Schema was extended additively (optional `target_ladder`) and the baseline
regenerated; `schema_conformance` reports breaking=0, additive=0 after baseline
update.

```text
cap.sh: preflight memory available_gb=103 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
memory_efficiency: determinism ok digest=41e91ee131b41244dd075a1f06744a234d575cd9576c9b804d8865531058d783
memory_efficiency: wrote research/receipts/t11_123_measurements/memory_efficiency_report.json digest=41e91ee131b41244dd075a1f06744a234d575cd9576c9b804d8865531058d783
memory_efficiency: wrote research/receipts/t11_123_measurements/memory_efficiency_report.md (38279 bytes)
cap.sh: group=107457 rc=0 sampled_group_peak_rss_kb=27756 max_process_vmhwm_kb=27756 elapsed_s=0.585
```

### T11.122.6 — existing-host exclusive-budget continuation protocol

Decision 0037 and `continuation-existing-host/plan.json` tie continuation to the
existing reserve-policy budget, preserve XCII.773 and the 200G OTS prereg
separately/immutably, and require witness-first, cgroup-only (`memory.max` only,
`memory.swap.max=0`, `OOMPolicy=continue`, no nested `RLIMIT_AS`), swap-off,
new separately registered prereg/OTS, and honest `no_verdict_resource`
classification. Actual host snapshot:

```text
MemTotal_kB=131564140 MemTotal_GiB=125.469
MemAvailable_kB=107421576 MemAvailable_GiB=102.445
reserve=8GiB max_safe_cap_kB=99032968 max_safe_cap_GiB=94.445 floor_GiB=94
```

Native policy audit recorded `max_safe_cap_bytes=101414977536 max_safe_cap_gb=94`
and exclusive-host `verdict=refuse reason=swap_on blockers=swap_on,lock_not_held,heavy_competitors`
(active swap `/dev/zram0`, build `rustc` competitor). The exact safe cap for
this snapshot is therefore **94 GiB**, derived by the policy, not hand-chosen;
it must be re-derived at launch. The pinned proof was **not executed** and no
verdict is claimed; the exact remaining blocker is recorded in decision 0037 §5.
Better algorithms are stated as reducing requirements for all 898 obligations,
separate from the mathematical verdict and without claiming HOL memory gains.

## 3. Tests and verification outputs

New and affected suites (`tests_affected_suites.txt`):
```text
t11_120_dev_row_freeze_census: 3 passed; 0 failed
t11_121_122_semantics_targets_plan: 5 passed; 0 failed
t11_123_memory_efficiency: 13 passed; 0 failed
t11_123_memory_efficiency_part2: 7 passed; 0 failed
t11_134_8_hardening_schema_lifecycle: 7 passed; 0 failed
```
Historical concrete/mutation tests:
- `t11_131_8b_python_test_batch concrete_counterexample`: 8 passed, 0 failed.
- `t11_131_8f_python_test_batch mutation_harness`: 15 passed, 0 failed.
- `t11_131_8f_python_test_batch sampled_mutation`: 13 passed, 0 failed
  (including `cli_check_modes_and_tamper_detection`, preserving XCII.772
  byte-reproducibility through the explicit legacy profile).
- `t11_131_7d_cache_prediction_snapshot_report_tools concrete_counterexample_parity`:
  1 passed, 0 failed.

Required checks (raw outputs in `research/receipts/t11_121_122-measurements/`):
```text
schema_conformance: {"schema":"tekmerion.schema-conformance/1","ok":true,"schema_count":70,"breaking_changes":0,"additive_changes":0,"errors":[]}
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
git status --porcelain -- '*.py': empty (0 lines)
wc -l research/axis-a/proof-consultations.jsonl: 0
```
Receipt lint (verbatim, `receipt_lint.txt`):
```text
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 4. Evidence and literature links

- Existing memory-efficiency literature ledger with verified citations:
  `research/receipts/t11_123_17-literature-ledger.md` (no new external source
  was fetched or invented here).
- Existing memory-efficiency foundations/part-2 receipts:
  `research/receipts/t11_123_memory_foundations.md`,
  `research/receipts/t11_123_memory_efficiency_part2.md`.
- XCII.772 sampled mutation harness evidence:
  `research/experiments/xcii772/{sample.json,results.json,report.json,report.md}`,
  `research/receipts/xcii772-sampled-mutation-harness.md`.
- Existing-host memory policy and continuation checks:
  `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`,
  `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md`,
  `research/receipts/xcii776-memory-policy-exclusive-host-audit.md`,
  `research/receipts/xcii775-resource-corrected-continuation-prereg.md`,
  `research/receipts/xcii773-attempt2-final-memory-run.md`.
- Doctrine/priority evidence: `research/DOCTRINE.md`,
  `research/decisions/0030-architectural-doctrine-and-898-integration.md`,
  `research/receipts/t11_132_9_priority_plan.md`.

## 5. Honest limitations and blockers

- **T11.121.6:** 50/55 rows have no committed original-engine reproduction or
  independent-verdict record (reported `unknown`, never upgraded); the 11
  current-engine drifted rows are pre-existing and not repaired here;
  `--check` therefore exits 1 truthfully.
- **T11.121.7:** only straight-line ARM is extended; 27 x86 rows remain
  `unsupported-arch-concrete-model`, 5 branch/loop ARM rows remain
  `concrete-model-unsupported`, 3 ARM rows compile but lack a committed concrete
  spec template; no x86 semantics are faked, and `proves_correct=false`.
- **T11.121.9:** the ledger is a planning/traceability record; it changes no
  coverage, admission, reserve or verdict, and names the existing blockers.
- **T11.122.3:** target-ladder ratios are under the declared structural
  owned-byte/model accounting (not process RSS), include 3 representation-only
  node/bit pairs, include honest negative/small ratios, and are **not**
  measured through the emitted HOL Light/OCaml pipeline; no HOL memory
  improvement is claimed.
- **T11.122.6:** no proof was executed. Exclusive-host mode is currently
  refused by the native audit (`swap_on`, `lock_not_held`,
  `heavy_competitors`); swap was not turned off, no process was killed, no new
  OTS-anchored existing-host preregistration was created, and the original
  XCII.773 evidence remains untouched and separate.
- **Pre-existing unrelated failures:** none observed in the targeted suites;
  full-suite validation was not run here beyond the affected suites and required
  checks above.

Prepared for orchestrator verification and publication.
