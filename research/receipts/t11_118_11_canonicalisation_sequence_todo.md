# T11.118.11 verification, T11.118 archive audit and TODO updates

- **Task:** T11.118.11 (P0) verification and T11.118 sequential TODO audit/archive.
- **Branch:** `staging`; repository `/mnt/1tb_kingston/Tekmerion`.
- **Date:** 2026-12-23.
- **Scope:** Verify the existing certified-canonicalisation implementation against
  the T11.118.11 acceptance criterion, audit T11.118.9/.11/.12/.16/.18 receipts
  against their stated acceptance, archive only the items whose acceptance is
  met, add concise progress notes for T11.137.3 and T11.137.4, and regenerate
  the TODO index. No Rust source change was needed. No protected/sealed path,
  OCaml bridge, `.py` file, or dependency was touched.

## 1. T11.118.11 verification (acceptance fully met)

Sources checked:

- `TODO.md` item `T11.118.11`;
- `research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md` §2
  and §6–§7;
- `src/tools/canonical_equivalence.rs` (2,844 lines),
  `src/bin/canonical_equivalence.rs`,
  `schemas/tekmerion.canonical-equivalence.v1.json`;
- `tests/t11_118_11_canonical_equivalence.rs` (8 `#[test]` functions);
- `research/receipts/t11_118-measurements/canonical_equivalence.json`.

The implementation is generic: a literal search for target/modulus/name
special-cases in `src/tools/canonical_equivalence.rs` produced no matches
(`grep -n -E 'p256|p384|p521|p252|montmul|BIGNUM|arm\.|x86\.' src/tools/canonical_equivalence.rs`
returned no lines). The module reuses the existing generic algebraic/relational
calculus (`BasePoly::modulus()`, `CanonicalRelationSet`, `ModularCongruence`,
`CanonicalDag`, `find_obstruction`, `satisfies`, `classify_obstruction`) and
carries replayable certificates rather than hash equality alone.

Coverage verified in code and tests:

- machine semantics / register names / commuting instructions:
  alpha-renaming preserving width tags, schedule normalisation, reordering
  validation and x86 state-transition certificate replay;
- algebraic expressions: associative/commutative flattening + sorting, zero/one
  identity removal, double-negation removal, declared rewrite steps with
  replayed side conditions and permutations;
- weighted sums/products/carries and relational systems/bases: canonical
  relation-set sorting/deduplication, exact canonical linear equations and
  product-accumulator relations;
- reduction identities/residues: canonical lowering through
  `ModularCongruence` with direction-distinct fingerprints;
- bounds: exact canonical closed intervals (`Const(5)` equals `Between(5,5)`,
  invalid intervals refused) and range facts;
- residual-directed discovery (DSFB) obstruction spaces, obligations and
  certificates: obstruction witness replay with `satisfies` and
  `classify_obstruction`, plus canonical obstruction render/fingerprint;
- construction graphs: label-preserving canonicalisation with a replayed node
  mapping; isomorphic renamed/reordered inputs canonicalise equal;
- sealed knowledge-policy fence: committed policy loading, exact mode/digest
  validation for development/production/sealed, prohibited-token refusal via
  the existing policy scanner, plus additive `--canonical-preflight` in
  `emit`/`emit_x86`;
- metrics: structural reuse through the existing canonical DAG (hash-consing
  intern hits/misses, unique vs expanded nodes/bytes, sharing ratio) and
  correspondence-check cost measurement.

The existing recorded limitations remain honest and do not block the stated
acceptance: the algebraic normal form does not implement distributivity or full
equality saturation; graph canonicalisation is label-preserving with an
original-id tie-break for fully symmetric nodes; canonicalisation is a
recognition/preflight layer and does not replace kernel adjudication.

### 1.1 Actual test run (capped)

Host preflight printed before the run (`free -g`, MemAvailable 86 GB, above the
48 GB requirement for a 16G cap):

```text
total        used        free      shared  buff/cache   available
Mem:             125          38          86           0           1          86
Swap:            125         112          13
```

Command:

```text
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_9_product_lattice_wiring --test t11_118_11_canonical_equivalence --test t11_118_12_worker_scaling --test t11_118_16_construction_context --test t11_118_18_entrypoint_reachability
```

Verbatim result summaries and test names:

```text
     Running tests/t11_118_11_canonical_equivalence.rs (target/debug/deps/t11_118_11_canonical_equivalence-275f86fd7a93ffa8)

running 8 tests
test algebraic_canonicalisation_has_replayable_certificates_and_refuses_tampering ... ok
test construction_graph_canonicalisation_is_isomorphic_and_refuses_malformed ... ok
test emit_canonical_preflight_cli_flag_is_additive_and_preserves_route_output ... ok
test emit_canonical_preflight_is_additive_and_policy_fenced ... ok
test knowledge_policy_fence_refuses_unknown_invalid_and_prohibited_inputs ... ok
test machine_canonicalisation_is_register_rename_and_commutation_invariant ... ok
test relational_residue_bounds_and_obstruction_canonicalisation ... ok
test report_is_deterministic_and_measures_reuse_and_correspondence_cost ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s

     Running tests/t11_118_12_worker_scaling.rs (target/debug/deps/t11_118_12_worker_scaling-e4d5e7034d94e396)

running 4 tests
test core_aware_plan_scales_with_cores_budget_request_and_hard_limit ... ok
test legacy_worker_plan_stays_compatible_with_recorded_function_fixtures ... ok
test per_worker_defaults_are_recalibrated_under_the_aggregate_budget ... ok
test worker_plan_enforces_aggregate_budget_and_fails_closed ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/t11_118_16_construction_context.rs (target/debug/deps/t11_118_16_construction_context-f1c7e614ad4fc063)

running 5 tests
test adaptive_exact_solver_consumer_records_context_and_refuses_without_capability ... ok
test context_owns_typed_state_with_deterministic_serialisation ... ok
test product_lattice_consumer_records_context_and_refuses_without_capability ... ok
test production_entrypoint_accepts_fresh_implementation_and_types_fresh_refusal ... ok
test standalone_tools_consume_the_shared_context ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.97s

     Running tests/t11_118_18_entrypoint_reachability.rs (target/debug/deps/t11_118_18_entrypoint_reachability-8fadffedee228ad2)

running 4 tests
test committed_private_rehearsal_makes_only_the_matching_shape_reachable ... ok
test no_rehearsal_is_not_reachable_and_exposed_only_witnesses_do_not_qualify ... ok
test rehearse_refuses_protected_targets_and_non_private_paths_without_spawning ... ok
test tampered_rehearsal_records_are_all_refused ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s

     Running tests/t11_118_9_product_lattice_wiring.rs (target/debug/deps/t11_118_9_product_lattice_wiring-6617c21375bb144a)

running 7 tests
test adapter_maps_shape_only_and_refuses_mismatch_or_malformed_reports ... ok
test decoded_adapter_recognizes_pure_product_and_lowers_through_shared_contract ... ok
test production_emitter_mont_route_uses_lattice_adapter_and_contract ... ok
test v4_derivation_rules_fail_closed_and_validate_shared_contract ... ok
test v4_emission_and_eligibility_validate_against_shared_mont_output_contract ... ok
test v4_typed_report_derives_supported_contracts_and_refuses_uncovered_class ... ok
test wiring_report_lowers_every_recognized_fixture_and_preserves_refusals ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.82s

cap.sh: group=1521041 rc=0 sampled_group_peak_rss_kb=431912 max_process_vmhwm_kb=251052 elapsed_s=5.070
```

### 1.2 Native report check and match with committed metrics

Command:

```text
target/debug/canonical_equivalence --root . > /tmp/canon_report_now.json
```

Selected verbatim fields (`jq`):

```json
{
  "algebraic": {
    "a_fingerprint": "4178c22b216b0f9d783c2c549f8260b4942f65199577c696e4e625b36922d36f",
    "a_render": "(* (+ y z) x)",
    "b_fingerprint": "4178c22b216b0f9d783c2c549f8260b4942f65199577c696e4e625b36922d36f",
    "correspondence_cost": {
      "checks": 2000,
      "checks_per_second_milli": 276510438,
      "elapsed_micros": 7233
    },
    "equivalent": true,
    "rewrite_steps": 2,
    "structural_reuse": {
      "expanded_bytes": 1528,
      "expanded_nodes": 10,
      "intern_hits": 5,
      "intern_misses": 5,
      "sharing_ratio_ppm": 2000000,
      "stored_bytes": 764,
      "unique_nodes": 5
    }
  },
  "bounds": {
    "const_interval_equivalent": true,
    "const_render": "[5]"
  },
  "construction_graph": {
    "edges": 2,
    "isomorphic_canonical_equal": true,
    "nodes": 3
  },
  "machine": {
    "a_fingerprint": "985015e2672d2d217d567d3f8b8b08959e4a8422f77c545f493eb6fd2c9addd8",
    "b_fingerprint": "985015e2672d2d217d567d3f8b8b08959e4a8422f77c545f493eb6fd2c9addd8",
    "c_fingerprint": "985015e2672d2d217d567d3f8b8b08959e4a8422f77c545f493eb6fd2c9addd8",
    "equivalent_under_register_rename_and_commutation": true
  },
  "obstruction": {
    "credit": "class=missing-machine-state-relation rule=structural:atom-absent-from-facts:y target=[1*y] facts=[1*x] witness=[1*y] dot=1",
    "present": true
  },
  "policy_fence": {
    "development_policy_valid": true,
    "prohibited_probe_refused": true,
    "sealed_policy_valid": true
  },
  "relational": {
    "equivalent": true,
    "lowered_equations": [
      "1*a*b + -B*hi + -1*lo = 0",
      "1*c*d + -B*hi2 + -1*lo2 = 0"
    ],
    "residue_direction_distinct": true
  },
  "schema": "tekmerion.canonical-equivalence/v1",
  "task": "T11.118.11"
}
```

Structural match against the committed receipt measurement (timing masked):

```text
jq -S 'del(.algebraic.correspondence_cost)' /tmp/canon_report_now.json > /tmp/canon_now_struct.json
jq -S 'del(.algebraic.correspondence_cost)' research/receipts/t11_118-measurements/canonical_equivalence.json > /tmp/canon_committed_struct.json
diff -u /tmp/canon_committed_struct.json /tmp/canon_now_struct.json
diff_rc=0
```

The committed timing sample differs as expected (real wall-clock sample):
committed `{"checks":2000,"checks_per_second_milli":78737057,"elapsed_micros":25401}`,
current run `{"checks":2000,"checks_per_second_milli":276510438,"elapsed_micros":7233}`.

**Conclusion for Task A:** acceptance is fully met by the existing committed
implementation, equivalence tests, policy fence, deterministic metrics and
receipt. No generic canonicalisation piece was missing for the stated
acceptance, so no source edit was made.

## 2. TASK B audit — items archived (only acceptance met)

Evidence tree is committed and mirrored at `gitea-ssh/staging` and
`bitbucket/staging` (`git --no-pager branch -vv` showed both at `1ed6f143`);
the five test suites above pass in the current tree.

Archived into `research/todo-archive/T11.118.md`:

- **T11.118.9** — acceptance: production wiring + kernel/row-speed demonstration
  **or precise blocker**, rule documented/enforced, tests, pushed/mirrored.
  Receipt `research/receipts/t11_118_9_production_wiring.md`: emitter
  montmul/montsqr routes use the product-lattice adapter + shared
  `MontOutputContract`, additive `--lattice-preflight`, v4 validates through
  `derive_v4_mont_contract`, decision 0036 records the rule and OCaml
  separation, exact mixed product/reduction blocker recorded, 7 tests pass.
  Acceptance met via the explicit "or precise blocker" clause.
- **T11.118.11** — acceptance: checked canonicalisation prototype + equivalence
  tests + metrics/receipt; pushed/mirrored. Verified in §1 above; 8 tests pass;
  structural report matches the committed measurement receipt.
- **T11.116.12/118.12** — acceptance: measured worker scaling/peak RSS/isolation
  tests; pushed/mirrored. Receipt §3 documents 1 GiB per-worker default,
  core-scaled plans, bounded 4-worker selftest with measured sampled peak RSS
  1,071,760 kB and per-child `RLIMIT_AS` isolation; 4 tests pass.
- **T11.118.16** — acceptance: concrete integration + end-to-end evidence or
  precise blocker; pushed/mirrored (criterion: at least one fresh/unfamiliar
  implementation through the exact production entry point to kernel-checked
  result or typed refusal, no new routine-specific proof text, measured
  accepted coverage and marginal cost). Receipt
  `research/receipts/t11_118_16_construction_context.md`: shared
  `src/tools/construction_context.rs` owns canonical semantics/workspace/
  dependency graph/residual state/capability tokens; product-lattice adapter,
  adaptive exact solver and incremental residual-directed discovery consumers
  wired (standalone tools included); fresh 9-limb p521 accepted through the
  exact production entry point and fresh derived defect typed-refused with
  `montgomery-no-result-store`; coverage/marginal cost measured; 5 tests pass.
  Honest scope recorded in the receipt (no kernel verdict claimed; cache/snapshot
  module consumer conversion remains follow-up).
- **T11.118.18** — acceptance: eligibility rule/tooling/tests + rehearsal
  evidence; pushed/mirrored. Receipt §4 documents
  `src/tools/reserve_entrypoint_reachability.rs` requiring a same-shape private
  development witness through the exact frozen
  `sealed_spend_gate::evaluate_plan_only_target -> tools/sealed_jail.sh --plan-only`
  chain with pinned emitter SHA-256, committed private rehearsal record
  `research/receipts/t11_118_18-entrypoint-rehearsal.json`, refusal of
  exposed-only/malformed/tampered/protected attempts, and 4 passing tests.

Items left open in `TODO.md` (no fake completion):

- `T11.118.13` — no width-parametric conversion produced; blocked by active
  OCaml T11.135.1 work.
- `T11.118.19`, `T11.118.20`, `T11.118.21` — no protected evaluation/spend and
  not started; blockers recorded in the existing receipt §5.

T11.137 progress notes added (checkboxes left open as requested):

- `T11.137.3` now points to
  `research/receipts/t11_137_intake_and_montmul_width_regression.md` with the
  no-narrowing root cause and exact emitter-close blocker;
- `T11.137.4` now points to the same receipt with the AGENTS.md rule 11
  amendment (read-only committed frozen-gate-oracle exception, Rust-only ban
  retained otherwise).

## 3. TODO index regeneration and lint (verbatim)

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2138937 B) and research/todo-index.md (1280329 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569
rc=0

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=96432 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
lint_rc=0

$ target/debug/todo_index --root . --check
todo_index: OK
check_rc=0
```

`TODO.md` size dropped from 99,995 to 96,432 bytes; limit 100,000 respected.

## 4. Receipt lint

```text
$ target/debug/receipt_lint research/receipts
REFUSED receipts/t11_118_16_construction_context.md
REFUSED receipts/t11_120_9_snapshot_provenance_invalidation.md
REFUSED receipts/t11_137_intake_and_montmul_width_regression.md
receipt_lint: 3 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=1
```

(Offender summary quoted; detailed snippets omitted so the pre-existing claims
are not repeated. All three offenders pre-date this task; this new receipt is
not listed among them and is accepted by the lint.)

## 5. Files changed in the working tree

```text
M TODO.md
M research/todo-archive/T11.118.md
M research/todo-index.json
M research/todo-index.md
A research/receipts/t11_118_11_canonicalisation_sequence_todo.md
```

No Rust source, schema, OCaml bridge, `.py`, protected/sealed path, or
dependency was changed.
