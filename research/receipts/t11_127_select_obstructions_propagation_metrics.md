# T11.127.7–.11 generic conditional-select, domain-aware obstruction classification, certified propagation, liveness invariant and amplification metrics

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `5eddd45d8dd30e75e5c60fa8e22d29bf9ab89cde`.
- **Date:** 2026-12-22.
- **Scope:** native Rust implementations, schemas, CLI subcommands, tests, committed decoded fixtures and deterministic measured outputs for T11.127.7, T11.127.8, T11.127.9, T11.127.10 and T11.127.11; honest plans/blockers for T11.127.12/.13/.14. Everything here is **not on the verdict path**. No HOL Light or OCaml build/proof was run. Protected paths were not opened or modified. `tools/bridge_fwd_mont.ml` and the active T11.135.1 OCaml root-elimination WIP were not touched. No `.py` file was created, edited, renamed or deleted (frozen-oracle parity stayed green). No dependency was added (`Cargo.toml`/`Cargo.lock` unchanged). Worktree edits await orchestrator verification/publication; checkboxes in `TODO.md` remain open.
- **Limitations first:** all arithmetic and checks are exact `BigInt`/rational/structural native checks, not HOL Light kernel theorems and not a production emitter wiring. T11.127.7's chain-compression pass is native and tested on committed decoded fixtures; wiring into `fwd_linearise_decoded` is blocked by the active T11.135.1 OCaml WIP in `tools/bridge_fwd_mont.ml`. T11.127.8 reports class counts over committed dumps/fixtures and synthetic cases; keyword/feature classification does not prove a resolution exists. T11.127.9 measurements come from a synthetic declared constraint system, not a committed proof workload. T11.127.10/.11 numbers are exact structural node-byte/fact accounting under declared models, **not process RSS** and not HOL integration.

## 1. Changed and added files

Tracked modifications:

- `src/tools/mod.rs` — declares `amplification_metrics`, `conditional_select`, `constraint_propagation`, `obstruction_domains`.
- `src/tools/memory_efficiency/liveness.rs` — T11.127.10 four-class liveness invariant, frontier formula, repeated-run invariance, structural classification and report builder.
- `src/bin/t11_127.rs` — added subcommands `conditional-select`, `obstruction-domains`, `constraint-propagation`, `liveness-invariant`, `amplification-metrics`.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after adding five additive schemas (86 schemas total).
- `TODO.md` — progress notes only; all T11.127 boxes remain open.

Added:

- `src/tools/conditional_select.rs`, `src/tools/obstruction_domains.rs`, `src/tools/constraint_propagation.rs`, `src/tools/amplification_metrics.rs`.
- `schemas/tekmerion.conditional-select.v1.json`, `schemas/tekmerion.obstruction-domains.v1.json`, `schemas/tekmerion.constraint-propagation.v1.json`, `schemas/tekmerion.liveness-invariant.v1.json`, `schemas/tekmerion.amplification-metrics.v1.json`.
- `tests/fixtures/t11_127_part2/decoded_add_sub_select.json`, `tests/fixtures/t11_127_part2/decoded_split_limit.json`.
- `tests/t11_127_part2_select.rs`, `tests/t11_127_part2_obstruction_domains.rs`, `tests/t11_127_part2_propagation.rs`, `tests/t11_127_part2_liveness_amplification.rs`.
- `research/receipts/t11_127_select_obstructions_propagation_metrics.md` (this receipt).
- `research/receipts/t11_127_measurements/part2/` — raw outputs (`free_before_build.txt`, `build_bins.txt`, `tests_new.txt`, `tests_touched.txt`, `conditional_select_report.json`, `obstruction_domains_report.json`, `constraint_propagation_report.json`, `liveness_invariant_report.json`, `amplification_metrics_report.json`, `schema_baseline_write.txt`, `schema_conformance.json`, `schema_conformance.txt`, `oracle_parity.txt`, `port_parity.txt`, `git_status.txt`, `git_status_py.txt`, `proof_consultations_check.txt`, `receipt_lint.txt`).

All evidence blobs are far below 8,388,608 bytes (largest raw output is `tests_new.txt` / `tests_touched.txt` build logs, well below the limit; report JSON files are under 24 KB).

## 2. T11.127.7 — generic conditional-select and binary-product handling

Implemented in `src/tools/conditional_select.rs` with schema `tekmerion.conditional-select/1` and CLI `t11_127 conditional-select [--root DIR]`.

- **Limb-wise select lemma:** `LimbSelectLemmaCertificate::derive` proves once symbolically by induction on the number of limbs `n` that for binary `b`, `val R = if b then X else D` (base `n=1` and inductive step `R_{n+1} = R_n + B^n s_n` verified over exact affine forms in `b` with formal `X_n`, `D_n`, `W = B^n`). Flags measured: `base_case_verified=true`, `step_verified=true`, `symbolic_n=true`, base `18446744073709551616` (2^64), concrete widths `[2,3,4,5,6,7,8,9,12]`, `concrete_instances_verified=18`.
- **Binary-product linearisation:** `BinaryProductLinearisation::derive/check` enforces the four exact inequalities `z >= 0`, `z <= v`, `z <= (2^64-1)*b`, `z >= v - (2^64-1)*(1-b)` for binary `b` and bounded `v`; `prove_binary_product_linearisation` checks both binary cases and corner values exactly. Measured: `symbolic_proof_verified=true`, `verified_cases=8`. Non-binary flags, out-of-range values/products and tampered inequalities/exactness are refused fail-closed.
- **Chain-compression pass:** `compress_decoded_relations` builds the carry dataflow graph over decoded add/sub relations, finds maximal carry/borrow chains, replaces each chain by a `TelescopingLinearCertificate` instance of its length plus a concrete `WeightedCarryTelescopeCertificate` when exact limb data is present (borrow chains are transformed exactly with `k_i = 1 - borrow_i`, `b_i = (B-1) - y_i`), recognises limb selects with the select lemma, and collects remaining chain-out/select flags. Splits are allowed only on those flags and refused beyond the explicit `<= 4` cap.
- **Committed decoded fixtures:** `decoded_add_sub_select.json` (base 10, 8 relations) compresses 2 chains of lengths `[4,3]`, cancels 5 intermediate carries, replaces 1 select, leaves split flags `["b3","c4","flag"]` and replaces 8/8 relations; both chain and select certificates verify. `decoded_split_limit.json` has 5 unlinked chain-out flags and is refused with `SplitLimitExceeded { count: 5, limit: 4 }`. Tampered carry values, unknown kinds, carry cycles and duplicate carry producers are refused. Fixture totals: `relations=13`, `chains_compressed=2`, `chain_relations_replaced=7`, `intermediate_carries_cancelled=5`, `select_relations_replaced=1`, `fixtures_refused=1`, `telescope_certificate_bytes=1781`.
- **OCaml blocker:** wiring into `fwd_linearise_decoded`/emitter in `tools/bridge_fwd_mont.ml` was not attempted or edited because that file is under active T11.135.1 root-elimination WIP; the report records this blocker.

Tests: `tests/t11_127_part2_select.rs` (5 tests: lemma/concrete widths, binary product checks/refusals, fixture compression and split cap, tamper/cycle/duplicate/unknown refusals, report/CLI determinism and schema).

## 3. T11.127.8 — domain-aware DSFB (residual-directed discovery) obstruction classification

Implemented in `src/tools/obstruction_domains.rs` with schema `tekmerion.obstruction-domains/1` and CLI `t11_127 obstruction-domains [--root DIR]`.

- Deterministic fail-closed classifier over nine classes with exactly the requested tokens: `linear_underdetermination`, `range_ambiguity`, `binary_ambiguity`, `integer_ambiguity`, `modular_ambiguity`, `quotient_ambiguity`, `nonlinear_ambiguity`, `iterative_ambiguity`, `conditional_ambiguity`. Each class carries candidate resolution steps.
- Rational obstructions (`linear_underdetermination`, nature `rational`) are separated from true domain obstructions (other eight classes, nature `domain`).
- Unknown class tokens, unknown feature tokens, empty evidence with no rational witness, missing/unknown structured kinds and malformed JSON are refused with typed `ClassifierError` variants.
- Additive integration: the report emits `defeater_ledger_addendum` entries with the committed ledger shape (`claim`, `defeater`, `status`, `history`) for observed classes; `research/defeater-ledger.json` is never edited.
- Committed fixtures classified (`sources` in the report):
  - `branch19_branch_obstruction_explanation.json`: 13 items (12 `binary_ambiguity`, 1 `linear_underdetermination`; 1 rational / 12 domain).
  - `run11_branch_obstruction_explanation.json`: 16 items (12 `binary_ambiguity`, 3 `linear_underdetermination`, 1 `range_ambiguity`; 3 rational / 13 domain).
  - `run7_branch_obstruction_explanation.json`: 9 items (8 `binary_ambiguity`, 1 `linear_underdetermination`; 1 rational / 8 domain).
  - `xcii744-dsfb-discovery-evidence.json`: 8 refused candidates classified (2 linear, 3 range, 1 nonlinear, 1 quotient, 1 iterative; 7 non-obstruction candidates skipped).
  - `research/failures`: 8 residual observations/diagnoses classified, 16 non-obstruction records skipped.
- Totals over committed fixtures: `items_classified=54`, `rational_obstructions=8`, `domain_obstructions=46`, `skipped_not_obstruction=23`; class counts: binary 32, iterative 5, linear 8, range 4, nonlinear 2, modular 1, quotient 1, conditional 1, integer 0. `integer_ambiguity` was not observed in the committed fixtures and is listed in `classes_not_observed`; it is covered by synthetic tests (all nine classes are tested in `tests/t11_127_part2_obstruction_domains.rs`).

Tests: `tests/t11_127_part2_obstruction_domains.rs` (4 tests: all nine classes/resolutions/refusals/precedence, committed counts and additive ledger addendum, malformed/missing/unknown refusal, CLI/schema).

## 4. T11.127.9 — unified certified constraint-propagation engine

Implemented in `src/tools/constraint_propagation.rs` with schema `tekmerion.constraint-propagation/1` and CLI `t11_127 constraint-propagation`.

- Exact fixed-point propagation over eight domains: binary, integer/divisibility, interval, affine, modular, polynomial/product, quotient and conditional.
- Every derived fact carries a compact derivation rule with premise fact ids and an `IrNodeKind` mapping (`certificate_ir::IrNodeKind`) and is independently rechecked by `check_derivation`; quotient propagation uses `quotient_calculus::DivisionCertificate` / `floor_division`; all arithmetic is exact `BigInt`.
- Determined variables are eliminated by exact affine substitution; obstructions are exact conflicting facts with DSFB classification hook (`obstruction_domains::classify_evidence`); malformed inputs, unknown/uncertifiable rules and tampered derivations are refused fail-closed.
- Synthetic hard system measurement (native prototype, declared fixture only): 22 declared constraints → 60 total facts, 38 derived facts, 4 iterations, 12 determined variables eliminated (`d,f,n,pa,pb,pc,qq,rr,sel,x,y,z`), 0 remaining affine constraints. Derived rule kinds include `binary_to_interval`, `value_to_interval`, `interval_intersection`, `divisibility_interval`, `affine_value`, `affine_interval`, `affine_substitute`, `congruence_combine`, `congruence_determines_value`, `product_value`, `product_interval`, `quotient_value`, `conditional_branch`, `conditional_range`.
- Eight domain obstruction cases (`binary`, `range`, `integer`, `modular`, `quotient`, `polynomial`, `conditional`, `affine`) all return `status=obstruction` with `dsfb_hook_agrees=true`; tampered derived fact is refused (`tamper_refused=true`).
- Clearly labelled native prototype; not HOL Light/production wiring.

Tests: `tests/t11_127_part2_propagation.rs` (4 tests: all-domain fixed point and elimination, tamper/malformed refusal, all obstruction classes with hook agreement, report/CLI schema/determinism).

## 5. T11.127.10 — mathematical liveness as an invariant and memory-aware schedule

Extended `src/tools/memory_efficiency/liveness.rs` with `StateClass` (`foundational_immutable`, `established_task`, `speculative`, `replay_frontier`), `check_liveness_invariants`, `repeated_run_invariance`, `classify_structural` and `build_liveness_invariant_report`; schema `tekmerion.liveness-invariant/1`, CLI `t11_127 liveness-invariant`.

- Invariants checked: dependency order preservation; live dependency frontier formula `M_pi = max_t sum_{v in L_pi(t)} s(v)` against `analyze_liveness` and `analyze_streaming` peaks; per-step frontier-after-step formula and frontier minimum; class partition of live bytes; foundational immutable state total accounted under allocated bytes; speculative state reclaimed at end; outputs not speculative; streaming replay peak match.
- Four-class synthetic fixture: 6 nodes, 104 allocated bytes, class totals foundational 8 / established 56 / speculative 32 / replay 8; peak live 72 bytes; `formula_peak_matches=true`, `frontier_formula_matches=true`, `frontier_min_matches=true`, `replay_peak_matches=true`, `speculative_retained_final=0`, `all_invariants_hold=true`.
- Repeated-run invariance: 8 repeats, `distinct_digests=1`, `invariant=true` (fixture digest `60e02ea5cf1111479887de0ec73d3330a527f1e4c9d5ff244fdad935e308d033`; schedule digest `d245b827479993c2eec0365928c03d2536f46cc0a1b188ef2cf9233c6de238a2`).
- Schedule comparison (existing pebbling/Sethi-Ullman/exact scheduler) on `unbalanced_branch_pair(1,8,4,16)`: declaration peak 40 bytes → scheduled 32 bytes (`exact`, `reduction_ppm=200000`; Sethi-Ullman/greedy 40 bytes). Structural node-byte accounting only; no HOL integration claimed.

Tests included in `tests/t11_127_part2_liveness_amplification.rs`.

## 6. T11.127.11 — permanent computational amplification metrics

Implemented in `src/tools/amplification_metrics.rs` with schema `tekmerion.amplification-metrics/1` and CLI `t11_127 amplification-metrics [--root DIR]`.

- Representation amplification at declared boundaries `A_i = memory_after / memory_before` as exact integer ppm, from committed `research/axis-a/mathematical-memory-ledger.json` `top_allocation_boundaries` (40 boundaries = 5 workloads × 8) plus a 3-boundary declared fixture (`kernel_term_ast → compact_certificate_ir` 375,000 ppm; `compact_certificate_ir → canonical_json_bytes` 1,333,333 ppm; `canonical_json_bytes → evidence_sha256_digest` 31,250 ppm).
- Committed boundary range: min 970,243 ppm, max 48,123,870 ppm; workload summary maxima (ppm): `tomont_p384` 2,092,803, `tomont_p384_trace` 2,157,282, `tomont_p384_trace_23g` 48,123,870, `dev_real_p384` 1,144,960, `dev_real_p384_memprof` 1,126,246.
- Structural sharing from `research/receipts/t11_123_measurements/memory_efficiency_report.json` (`dag_sharing.shared_fixture`): expanded nodes 2047 vs unique nodes 11; expanded bytes 317,279 vs stored 1,759; `sharing_ratio_ppm=180374644`; stored/expanded `5544` ppm.
- Allocation/liveness: `total_allocated_bytes=1759`, `peak_live_bytes=322`, `allocation_amplification_ppm=5462732`, `peak_reduction_ppm=816941`; `unbalanced_branches` workload peak 2048 vs declaration 2112, reduction 522,388 ppm.
- Replay/certificate: `replay_ops=248` (128 boundary records + 64 local steps + 56 links), `replay_amplification_ppm=1260914` (28,160 model bytes / 22,333 serialized bytes), `replay_retention_amplification_ppm=62036111` (22,333 / 360 retained model bytes), `certificate_amplification_ppm=1260914`.
- Failure retention declared structural fixture: pre-attempt live 100 bytes, post-failure live 100 bytes, retention 0 bytes (speculative failed-attempt nodes reclaimed at last use).
- Discovery from `research/receipts/xcii734-incremental-dsfb-benchmark.json`: total candidate evaluations 172, total useful relationships 20, `work_per_useful_ppm=8600000`.
- Regression gate: self-candidate passes (`self_candidate_pass=true`), synthetic replay regression rejected (`regression_rejected=true`); explicit unit tests cover regression and absolute-limit refusal.
- Explicitly structural accounting, not process RSS.

## 7. T11.127.12/.13/.14 — honest plans and blockers

These are recorded honestly in `TODO.md` and not fabricated here:

- **T11.127.12 (memory-complexity research programme):** needs controlled admissible populations independently varying width, instruction count, relationship density, coefficient size, dependency depth and speculative construction count, plus repeated controlled runs and an empirical `M(n) ≈ a n^k + b` fit. Existing structural hooks (`memory_efficiency` scaling bench, liveness accounting) are the substrate, but the population/growth measurement has not been performed; the incomplete 22.82 GiB run is not used as a denominator. No growth exponent is claimed.
- **T11.127.13 (coverage leverage and production integration):** prospective `L(c)=Delta accepted/C_engineering` toward 898/898 requires end-to-end strict admissions on admissible workloads and crosses the active T11.135.1/protected-target boundaries. No new admission or leverage number is claimed; the new primitives/schemas exist for later attribution.
- **T11.127.14 (implementation-isolated vs end-to-end architectural comparisons):** requires extending the existing measurement gate with comparison-class validation and the physical/managed/representation/execution/certificate/assurance/provenance/reproducibility dimensions. The current work adds structural metrics and a regression gate only and does not claim the extended comparison gate is implemented.

## 8. Commands run and exact outputs

All builds/tests ran through `tools/cap.sh` with `free -g` available memory ≥ 3× the 8G cap, the required `CARGO_PROFILE_*` environment and `-j1`.

`free -g` before build (`part2/free_before_build.txt`):

```text
              total        used        free      shared  buff/cache   available
Mem:             125          34          90           0           2          91
Swap:             125          63          62
```

Build (native bins `t11_127`, `schema_conformance`, `receipt_lint`, `oracle_parity`, `port_parity`) rc=0; last lines:

```text
warning: `tekmerion` (lib) generated 245 warnings (run `cargo fix --lib -p tekmerion` to apply 123 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 51.37s
cap.sh: group=1848701 rc=0 sampled_group_peak_rss_kb=4108204 max_process_vmhwm_kb=4143904 elapsed_s=51.477
```

New tests (`part2/tests_new.txt`) rc=0:

```text
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.84s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Touched existing suites (`t11_127_proof_tree`, `t11_127_construction_boundary`, `t11_127_theory_exploration`, `t11_127_instruction_corpus`, `t11_127_progress_search`, `t11_123_memory_efficiency`; `part2/tests_touched.txt`) rc=0:

```text
running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.88s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
```

Schema baseline write (`part2/schema_baseline_write.txt`):

```text
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (86 schema(s))
```

Schema conformance (`./target/debug/schema_conformance --root . --json`; `part2/schema_conformance.json`; text summary `part2/schema_conformance.txt`):

```text
schema_conformance: ok (86 schema(s), breaking=0, additive=0)
```

Freeze/parity/status checks:

```text
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
git status --porcelain -- '*.py' -> empty (0 bytes)
wc -l research/axis-a/proof-consultations.jsonl -> 0 research/axis-a/proof-consultations.jsonl
```

Receipt lint result is recorded in `part2/receipt_lint.txt` (run after this receipt was written; see the file for the verbatim final line).
