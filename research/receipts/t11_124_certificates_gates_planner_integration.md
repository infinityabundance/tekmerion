# T11.124 native certificate families, assumption closure, memory gate, planner and multiplier ledger receipt (T11.124.4/.8/.11/.12/.13; blockers for .1/.5/.6/.7/.9/.10)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `d2bc3940226161a6ba34a011f835472b2edd24c8`.
- **Date:** 2026-12-22.
- **Scope:** native Rust implementations, CLIs, additive schemas, tests and deterministic measurements for T11.124.8, T11.124.4, T11.124.11, T11.124.12 and T11.124.13, plus exact honest blockers for T11.124.1, .5, .6, .7, .9 and .10. Everything here is **not on the verdict path**. No HOL Light/OCaml build or proof build was run. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`, answer texts) were never opened; `research/axis-a/answer-self-containment.json` was read as committed aggregate facts only. `tools/bridge_fwd_mont.ml` and active T11.135.1 root-elimination work were not touched. No `.py` file was created, edited, renamed or deleted; the 29 frozen manifest entries are byte-identical (oracle freeze verified below). No dependency was added (`Cargo.toml`/`Cargo.lock` unchanged). Orchestrator owns commit and publication.
- **Limitations first:** T11.124.8 certifies exact supplied limb equations and concrete weighted-carry instances with `ExactInt`/`BigInt` arithmetic; it is not a universally quantified HOL kernel theorem and not a production emitter integration. The non-linear product identities, inequality/rounding conditions and machine-correspondence conditions are identified per family but are not implemented by this module. T11.124.4 is a syntactic variable-sharing relevance closure over linear forms and committed linear-bound system text; it does not decide or prove obligations and is not wired into the OCaml bridge. T11.124.11 reads committed metadata and measurement summaries; it does not measure process RSS, and no per-row peak exists for any of the 246 accepted self-contained rows (reported honestly as 0 measured and 246 unavailable with blockers). T11.124.12 ratios are exact integer ppm/exact counts derived from committed ledger fields or the committed certificate-IR measurement; unavailable certificate term counts stay null and predicted inputs are labelled `predicted`. T11.124.13 maps prototypes to tasks/evidence/blockers; no production integration or kernel-verified reduction is newly claimed, and 898/898 remains unmet at 279 accepted and 246 strict self-contained. Checkboxes in `TODO.md` stay open.

## 1. Changed / added files

Tracked modifications:

- `src/tools/mod.rs` — declares `assumption_closure`, `certificate_families`, `memory_aware_planner`, `memory_reduction_ledger`, `memory_regression_gate`.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after adding five additive schemas (`schema_count` 76, breaking 0, additive 0).
- `TODO.md` — T11.124 native progress note only; every checkbox remains open.

Added:

- `src/tools/certificate_families.rs` — T11.124.8 ten-family stage ledger, generic linear-carry transfer and negative refusals.
- `src/tools/assumption_closure.rs` — T11.124.4 generic transitive variable-sharing relevant-assumption closure.
- `src/tools/memory_regression_gate.rs` — T11.124.11 fail-closed memory regression gate, instrumentation/source validation, honest coverage, scaling/tightness summaries.
- `src/tools/memory_aware_planner.rs` — T11.124.12 information-density metrics and exact-integer planner.
- `src/tools/memory_reduction_ledger.rs` — T11.124.13 multiplier integration ledger, completed-run anchored ladder and 898/898 tracking.
- `src/bin/certificate_families.rs`, `src/bin/assumption_closure.rs`, `src/bin/memory_regression_gate.rs`, `src/bin/memory_aware_planner.rs`, `src/bin/memory_reduction_ledger.rs` — native CLIs.
- `schemas/tekmerion.certificate-family-ledger.v1.json`, `schemas/tekmerion.assumption-closure.v1.json`, `schemas/tekmerion.memory-regression-gate.v1.json`, `schemas/tekmerion.memory-aware-planner.v1.json`, `schemas/tekmerion.memory-reduction-ledger.v1.json` — additive schemas (`/1` contracts).
- `tests/t11_124_certificate_families.rs`, `tests/t11_124_assumption_closure.rs`, `tests/t11_124_memory_regression_gate.rs`, `tests/t11_124_memory_aware_planner.rs`, `tests/t11_124_memory_reduction_ledger.rs`.
- `research/receipts/t11_124_certificates_gates_planner_integration.md` — this receipt.
- `research/receipts/t11_124_measurements/` — raw outputs listed in section 8.

## 2. T11.124.8 — generalise bounded certificates across arithmetic families

`src/tools/certificate_families.rs` records a deterministic ten-family stage ledger covering ADD carry conservation, SUB borrow conservation, CMUL weighted scalar relationships, CMADD/MADD product/accumulation, MUL/SQR product-lattice identities, TOMONT conversion, DEMONT reduction/output, MONTMUL cancellation, MONTSQR symmetric products and modular quotient/remainder where linear. Every family names its linear mechanism, its nonlinear parts, inequality parts, machine-correspondence parts, the required separate certified construction, existing native support paths, and honest wiring (`standalone-native-prototype; not wired into the HOL verdict path`).

The generic transfer builds local equations `c*a_i + b_i + k_i = r_i + B*k_{i+1}` and the weighted target from supplied limb data, calls the existing sparse exact `linear_certificate::find_certificate_with_budgets` search, independently replays the exact integer combination (`D*target - sum mu_i*fact_i == 0`), and independently re-checks the concrete instance with `certificate_generalisation::WeightedCarryTelescopeCertificate`. The implementation does not branch on a routine name, modulus or literal; ADD, SUB and CMUL flow through the same equation builder and checker. SUB uses the borrow role mapping `a=result`, `b=subtrahend`, `r=minuend`, `k=borrow` and requires coefficient 1 (binary borrow conservation).

Measured totals from `research/receipts/t11_124_measurements/certificate_families_measurements.json` (widths 2..9, bases 10/16/256):

```json
{"families":10,"transferred_families":3,"transfer_instances":24,"facts_checked_sum":132,"eliminations_sum":1188,"fill_in_sum":108,"certificate_canonical_bytes_sum":2010,"negative_checks":4,"negative_checks_refused":true}
```

All 24 transfer instances returned `integral_certificate=true`, `denominator="1"`, `concrete_verified=true` and `rank_facts == rank_with_target`. The four negative checks were refused fail-closed with codes `out-of-span`, `budget-exceeded`, `concrete-refused` and `invalid-fixture`:

```json
[{"id":"out_of_span_target","refused":true,"refusal_code":"out-of-span"},{"id":"budget_exceeded","refused":true,"refusal_code":"budget-exceeded"},{"id":"tampered_concrete_result","refused":true,"refusal_code":"concrete-refused"},{"id":"invalid_base_fixture","refused":true,"refusal_code":"invalid-fixture"}]
```

## 3. T11.124.4 — generic relevant-assumption closure prototype

`src/tools/assumption_closure.rs` computes the transitive variable-sharing closure: start from the goal's nonzero atoms, retain any assumption sharing an active variable, add its variables, and iterate to a fixed point. It supports the existing `arith_derive::LinearForm` representation and parses committed `tekmerion-linear-bound-system/v1` text from `research/fixtures/linear-bounds/cases.json`. Duplicate ids, malformed systems and missing inputs are refused fail-closed.

Measured committed-fixture result from `research/receipts/t11_124_measurements/assumption_closure_measurements.json`:

```json
{"cases_measured":11,"cases_without_system_skipped":0,"assumptions_initial_sum":41,"assumptions_retained_sum":41,"assumptions_eliminated_sum":0,"assumption_reduction_ppm":0}
```

The committed fixtures are small connected systems, so their closure eliminates zero assumptions; that is reported as measured, not dressed up. A clearly labelled synthetic Stage-0-shape stress case (46 assumptions, 6-step transitive chain, 40 unrelated assumptions) measured:

```json
{"initial_assumptions":46,"retained_assumptions":6,"eliminated_assumptions":40,"reduction_ppm":869565}
```

**Exact blocker:** OCaml bridge production wiring is blocked by active T11.135.1 root-elimination/decide-outside work in protected `tools/bridge_fwd_mont.ml`; this brief forbids touching that WIP and forbids HOL/proof builds. The Rust library/CLI is a native prototype only.

## 4. T11.124.11 — permanent memory/scaling regression gates and census metrics

`src/tools/memory_regression_gate.rs` extracts each available measured row from the committed memory ledger, validates required instrumentation keys (`options`, `patch_profile`, `probe_source_sha256`), checks the row source against the ledger provenance SHA-256, and fails closed on missing/malformed instrumentation, missing/zero peaks, missing baselines and `peak > 2 * baseline`. The self-test confirmed pass at exactly 2x, refusal at `2x + 1` (`peak-more-than-doubled`), and refusal for malformed instrumentation, missing peak and missing baseline (`all_expected_behaviours_observed=true`).

Available rows (5 ledger workloads over 2 tasks; all `ingress_ok=true`):

| row | task | peak_live_bytes | peak_rss_kb | cgroup_peak_bytes |
|---|---|---:|---:|---:|
| tomont_p384 | arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT | 218895600 | 360240 | 12292866048 |
| tomont_p384_trace | arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT | 436860480 | 509868 | 4294967296 |
| tomont_p384_trace_23g | arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT | 21548603688 | 21355860 | 24696061952 |
| dev_real_p384 | arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT | 105261768 | 237088 | 397303808 |
| dev_real_p384_memprof | arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT | 474580872 | 663744 | 713015296 |

Coverage over the committed self-containment facts is reported exactly and without fabricated peaks:

```json
{"coverage_total_rows":898,"accepted_rows_reported":279,"self_contained_rows_reported":246,"unbound_rows_reported":33,"self_contained_total":246,"measured_distinct_tasks":2,"self_contained_with_measurement_count":0,"self_contained_unavailable_count":246,"self_contained_coverage_ppm":0}
```

Both measured tasks are outside the 246 accepted self-contained rows: `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` has committed coverage status `unsupported`, and `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` is not in `coverage.csv`. All 246 unavailable self-contained rows and their blocker are listed in the measurement JSON. Blockers also record that the 33 unbound accepted rows need sanctioned evidence repair and that per-row census peaks require the authorized full census run (T11.124.7); no HOL build was run here.

Scaling and certificate tightness from the committed `memory_efficiency_report.json` (Rust-native structural accounting, not HOL memory):

| dimension | classification | local_slope_ratio_ppm | endpoint_growth_ratio_vs_x_ppm | rows | tightness available/within_2x | tightness range ppm |
|---|---|---:|---:|---:|---:|---|
| limb_width | approximately_linear | 1005540 | 723742 | 6 | 6/6 | 730547..745602 |
| instruction_node_count | approximately_linear | 1004303 | 909908 | 5 | 5/5 | 666666..666666 |
| relationship_edge_count | approximately_linear | 1000000 | 117647 | 5 | 0/0 | series has no space-certificate fields |

Standard space-certificate tightness from the same committed report: `chain_64_size512` 666666 ppm, `balanced_tree_d5_size512` 875000 ppm, `diamond_size512` 750000 ppm, `shared_fanout_8_size512` 900000 ppm; the deliberately looser `chain_64_size512_declared_4x_bound` is 166666 ppm and `within_2x=false`. New tests also measure direct near-linear scaling over the existing `memory_efficiency` builders for limb width 2..10, instruction chains 4..64 and linear-system relationship rows 2..32; all passed.

## 5. T11.124.12 — information density and memory-aware discovery planner

`src/tools/memory_aware_planner.rs` computes deterministic integer/ppm metrics from committed facts. Measured values from `research/receipts/t11_124_measurements/memory_aware_planner_measurements.json`:

| workload | checked | peak per completed proof | bytes/unique node ppm | alloc/retained node ppm | memory/relationship ppm | sharing ratio ppm | unnecessary retained | repeated normalisation |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| tomont_p384 | false | null | 24000000 | 3745556195192 | 1683812307692 | 2174446 | 0 | 381 |
| tomont_p384_trace | false | null | 24000000 | 3584093338484 | 3360465230769 | 3666692 | 0 | 0 |
| tomont_p384_trace_23g | false | null | 24000000 | 11168000180483 | 165758489907692 | 3666692 | 0 | 0 |
| dev_real_p384 | true | 105261768 | 24000000 | 546731314932 | 506066192307 | 3816796 | 0 | 9 |
| dev_real_p384_memprof | true | 474580872 | 24000000 | 2133209288228 | 2281638807692 | 3816796 | 0 | 9 |

The ledger records no final certificate count, so `intermediate_terms_per_final_certificate` is null for ledger workloads; the committed certificate-IR measurement supplies the measured value: nodes 9, roots 7, intermediate nodes 2, `intermediate_terms_per_final_certificate_ppm=285714`, `bytes_per_unique_node_ppm=654111111`, `allocated_bytes_per_retained_node_ppm=621333333`, `structural_sharing_ratio_ppm=1236051`, `memory_per_established_relationship_ppm=1864000000`, `sharing_reduction_ppm=190972`.

Adjudicated coverage from committed facts: total 898, accepted 279, self-contained 246, unbound 33, distinct unbound identifiers 12, strict coverage `273942` ppm.

The exact-integer planner minimizes `J(d)=alpha*T(d)+beta*M_peak(d)+gamma*A(d)+delta*S(d)` with declared weights `{alpha:1,beta:1,gamma:1,delta:1}`, requires identical assurance and refuses missing metrics. Measured checked ranking (identical assurance `development-kernel-checked:P_TOMONT_REAL_P384_CORRECT`):

```json
[{"rank":1,"id":"measured:0:dev_real_p384","score":"105542966"},{"rank":2,"id":"measured:1:dev_real_p384_memprof","score":"474862070"}]
```

Predicted-vs-measured demonstration uses a declared demonstration assurance (not a kernel-checked claim): the predicted streaming-replay candidate has `m_peak`, `a`, `s` provenance `predicted` and `t` provenance `measured`, while the baseline is all `measured`; the report sets `all_measured=false` and `mixed_provenance=true`. Tie-break sorts identical scores by candidate id (`plan_a` before `plan_b`, score `"1015"`). Refusal demos returned `non-identical-assurance`, `missing-metric` and `empty-candidates`. Unit tests additionally checked weight-driven order flipping, score overflow refusal, duplicate id and missing assurance.

## 6. T11.124.13 — multiplier integration ledger, anchored ladder and 898/898 tracking

`src/tools/memory_reduction_ledger.rs` maps nine mechanisms (snapshots, certified canonicalisation, generalisation, hash-consing, liveness analysis, incremental computation, residual-directed discovery (DSFB), dependency-directed invalidation and memory-aware planning) to implementation paths, tasks, receipts/evidence and named blockers; every referenced path is checked to exist and missing inputs fail closed. Every mechanism is labelled a native prototype or native prototype with selected production evidence; no new production-verified kernel-checked reduction is claimed.

The anchored ladder uses only completed measured runs with `checked=true`, verdict `status=checked` and positive recorded `rss_summary.max_peak_bytes`. Nine completed runs parsed (peaks in bytes: 397303808, 454541312, 466337792, 404275200, 458412032, 349376512, 269930496, 354222080, 341618688). The primary anchored bar is the documented ~0.39 GB private witness run `research/receipts/t11_123_1-measurements/dev_real_p384.json` (SHA-256 `2d2c3ae3fdf9062ce741215907524c19733f5a96091a276e56d27dfcd06e336d`) with `baseline_bytes=397303808`:

| multiplier | bytes |
|---:|---:|
| 2 | 794607616 |
| 5 | 1986519040 |
| 10 | 3973038080 |
| 25 | 9932595200 |
| 50 | 19865190400 |
| 100 | 39730380800 |

Current committed 898/898 tracking (`coverage-summary.json` + `answer-self-containment.json`): total 898, accepted 279 (`310690` ppm), strict self-contained 246 (`273942` ppm), unsupported 619, official failures 0, superseded 0, unbound 33, distinct unbound identifiers 12, remaining unaccepted 619, remaining to strict self-contained 652, `objective_898_of_898_met=false`. The report states explicitly that production verified reductions outrank standalone prototypes and that one completed 10x reduction beats ten prototypes.

## 7. Exact blockers for T11.124.1/.5/.6/.7/.9/.10

- **T11.124.1 / .5 / .6 / .7:** blocked by active T11.135.1 root-elimination/decide-outside work-in-progress in protected `tools/bridge_fwd_mont.ml` and by the absence of a completed authoritative development `tomont_p384` kernel verdict. The latest recorded state in `TODO.md` and `research/receipts/t11_124_1-fwd-rounding-decide.md` ends in `FWD_UNCERTIFIABLE_ATOM` for residual quotient atoms (binary free carry atoms and non-binary word/input atoms). This brief was forbidden to touch OCaml WIP or run HOL/proof builds, so no completed verdict, full census re-emission or route-wide guard proof is claimed.
- **T11.124.9:** native streaming and liveness-aware replay prototypes exist (`src/tools/memory_efficiency/replay.rs` and `certificate_ir::streaming_replay` with bounded live state and reclamation tests), but integration with architectural multipliers and production emission is not wired; no production memory reduction is claimed.
- **T11.124.10:** requires a formal compact certificate-checker specification and soundness proof inside HOL plus executable-checker integration; not claimed here. The Rust checkers are concrete exact verifiers, not a HOL reflective checker.

## 8. Commands and raw outputs (verbatim)

Raw outputs are under `research/receipts/t11_124_measurements/`.

### 8.1 `free -g` before build (`free_before_build.txt`)

```text
               total        used        free      shared  buff/cache   available
Mem:             125          27          96           0           2          97
Swap:            125          58          66
```

Available 97 GiB is at least 3 × 8 GiB cap.

### 8.2 Capped build (`build.txt`)

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo build --offline -j1 \
    --bin certificate_families --bin assumption_closure \
    --bin memory_regression_gate --bin memory_aware_planner \
    --bin memory_reduction_ledger --bin schema_conformance \
    --bin oracle_parity --bin port_parity --bin receipt_lint
```

Decisive lines:

```text
warning: `tekmerion` (lib) generated 242 warnings (run `cargo fix --lib -p tekmerion` to apply 123 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 48.08s
cap.sh: group=1032726 rc=0 sampled_group_peak_rss_kb=3284468 max_process_vmhwm_kb=3350668 elapsed_s=48.283
```

### 8.3 New and touched test suites (`tests_t11_124_and_touched.txt`)

Command:

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo test --offline -j1 \
    --test t11_124_certificate_families --test t11_124_assumption_closure \
    --test t11_124_memory_regression_gate --test t11_124_memory_aware_planner \
    --test t11_124_memory_reduction_ledger --test t11_125_quotient_calculus \
    --test t11_125_certificate_generalisation --test t11_125_certificate_ir \
    --test t11_134_8_hardening_schema_lifecycle
```

Verbatim summaries:

```text
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.21s
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.01s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.22s
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.89s
cap.sh: group=1035603 rc=0 sampled_group_peak_rss_kb=644152 max_process_vmhwm_kb=444752 elapsed_s=81.722
```

All 9 test binaries passed (52 tests total).

### 8.4 Measurement CLIs (`cli_cap_log.txt`, five measurement JSON files)

All five CLIs ran sequentially under `tools/cap.sh 8G -- ... --root . --json` and returned rc 0:

```text
cap.sh: preflight memory available_gb=98 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1050674 rc=0 sampled_group_peak_rss_kb=3352 max_process_vmhwm_kb=3352 elapsed_s=0.053
cap.sh: preflight memory available_gb=99 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1050722 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.026
cap.sh: preflight memory available_gb=99 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1050756 rc=0 sampled_group_peak_rss_kb=92052 max_process_vmhwm_kb=99344 elapsed_s=0.609
cap.sh: preflight memory available_gb=99 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1050881 rc=0 sampled_group_peak_rss_kb=91824 max_process_vmhwm_kb=99232 elapsed_s=0.594
cap.sh: preflight memory available_gb=99 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1051006 rc=0 sampled_group_peak_rss_kb=23332 max_process_vmhwm_kb=23332 elapsed_s=0.961
```

### 8.5 Schema baseline and conformance

```sh
./target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json
./target/debug/schema_conformance --root . --json
```

Write output (`schema_baseline_write.txt`):

```text
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (76 schema(s))
```

Conformance summary from `schema_conformance.json`:

```json
{"ok":true,"schema_count":76,"breaking_changes":0,"additive_changes":0}
```

### 8.6 Oracle freeze, port parity, Python status, proof consultations

```text
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
```

`git status --porcelain -- '*.py'` output (`git_status_py.txt`) is empty. `wc -l research/axis-a/proof-consultations.jsonl` output (`proof_consultations_check.txt`):

```text
0 research/axis-a/proof-consultations.jsonl
```

Full worktree status is stored in `git_status.txt`; only the intended files listed in section 1 are modified or added. Receipt lint output is stored in `receipt_lint.txt`; its final line is:

```text
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```
