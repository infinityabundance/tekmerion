# T11.118.9 — production wiring of product-lattice adapter, shared MontOutputContract, and v4 single source of truth

- **Task:** T11.118.9 (P0)
- **Branch:** `staging`
- **Base commit:** `20aee0df`
- **Date:** 2026-12-23
- **Scope:** production Rust wiring + tests + decision/receipt only. No Python was
  invoked, no `.py` file was edited, no OCaml bridge or protected/sealed path was
  edited, no dependency was added, nothing was committed or pushed.

## 1. What was wired

### 1.1 Product-lattice recognition into the production emitter `montmul`/`montsqr` route

- `src/tools/product_lattice.rs`
  - added `decode_text_for_arch(text, source, arch)` (production callers already
    know the decoded architecture; source auto-detection is no longer required);
  - generic ARM `ldp` decoding (two loads, matching the existing `stp` store
    handling), generic x86 memory-operand size-prefix stripping
    (`qword ptr`/`dword ptr`/...) and canonical 64-bit register aliases for
    32-bit spellings (e.g. `xor r10d, r10d`).
- `src/tools/arith_derive/product_lattice_bridge.rs`
  - `DecodedInstruction` and `recognize_decoded_instructions(arch, instructions)`
    adapt a production emitter's decoded instruction span to the recogniser;
  - `recognize_source_for_arch` explicit-architecture entry;
  - `ProductLatticeRecognition::from_decoded_plan(arch, operation, limbs)` lowers
    an emitter-decoded product/square plan shape into the same typed adapter when
    the source-text recogniser refuses a mixed product/reduction routine;
  - `operation_checked` now matches the lattice arithmetic kind (`Product` vs
    `Square`), so reduced and almost-Montgomery operations share the same shape
    contract instead of being refused as a relabel.
- `src/tools/emit.rs`
  - added `mont_product_lattice_preflight`, called on both the ARM and x86
    `montmul`/`montsqr` route branches before the portfolio close is selected;
  - it builds a typed `ProductLatticeRecognition` -> `MontConstructionCore`
    construction with the conclusion's `MontOperation` and
    `MontOutputContract::preset_contract()`, validates the local/quotient/
    correction relational IR, and records the result;
  - added the additive `--lattice-preflight` flag. With the flag absent no
    emitted or stdout byte changes; with it, a validated `LATTICE_PREFLIGHT`
    line is printed or a typed refusal is returned through the production
    entrypoint. `lattice_preflight` was threaded through
    `build_arm_with_spec_mode` / `build_x86_with_spec_mode`; the public
    `build_arm_with_spec` / `build_x86_with_spec` wrappers keep the absent-flag
    behaviour.
  - **Exact remaining blocker (recorded, not hidden):** the assembly-source
    product-lattice recogniser requires a pure product phase, while accepted
    Montgomery routines interleave product and reduction (observed
    `product=1..101 reduction=62..101` for ARM p256 alt and
    `product=1..48 reduction=49..149` for x86 p256 alt). Source recognition is
    therefore refused for those mixed routines and the emitter lowers the
    decoded plan shape through the same typed adapter/contract; the recorded
    `basis=decoded-plan` line makes the fallback explicit. Closing the blocker
    needs a generic product-phase splitter (or recogniser support for mixed
    product/reduction regions); no target/modulus/routine literal participates
    in the current lowering.

### 1.2 v4 eligibility fields and emission share one `MontOutputContract`

- `src/tools/reserve_scope.rs`
  - added `validate_v4_contract_fields`, which calls the shared
    `derive_v4_mont_contract` + `validate_v4_mont_derivation` in
    `arith_derive::v4_contract`;
  - `derive_target_contract_from_query` (the production emission path used by
    `reserve_v4_metadata::build_contracts_document`) validates its derived
    fields through it;
  - `load_target_contracts_v4` and `evaluate_candidate_v4` (the production
    eligibility paths used by `reserve_populations`) validate loaded/used
    contract rows through it and fail closed if fields diverge;
  - `constant_multiply_mod` remains the shared calculus's deliberate
    `V4NoMontgomeryOperation` typed refusal.
- Frozen emission bytes are unchanged: the committed
  `research/axis-a/reserve-target-contracts-v4.json` equals the bytes emitted by
  `reserve_v4_metadata::build_contracts_document` (asserted by the new test).

### 1.3 OCaml bridges — deliberate separation recorded

`tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml` were **not edited**:

```text
070e4cd0176592ed8702b97cc2b14b49e31dcc3b217c9ffd97cb93e59510a423  tools/bridge_fwd_mont.ml
afaba16b768fec63eb021aee018b44b63a0e617a3053c9ad252fca14175ff107  tools/bridge_cmul.ml
```

Blocker: active T11.135.1 root-elimination work is in flight in these files and
they carry discovered-level proof state. Decision 0036 appendix records the
deliberate separation and migration plan (move output-contract selection to the
shared `MontOutputContract`/typed roles after T11.135.1 lands, prove
byte-identical or deliberately re-recorded emission, add parity tests).

### 1.4 Rule documentation and process enforcement

- `research/decisions/0036-no-new-standalone-prototype-until-wired.md`: updated
  item 4 and added the 2026-12-23 appendix recording this production wiring, the
  mixed-region blocker, the v4 single source of truth, and the OCaml separation.
- `TODO.md`: added a concise 2026-12-23 progress note under T11.118.9; the queue
  item remains open (remaining blocker above; not marked done).
- `research/todo-index.{json,md}` regenerated so `todo_lint` is clean.

## 2. Validation — actual commands and verbatim outputs

### 2.1 Host preflight and build

Initial `free -g` at task start (8G cap preflight attempt):

```text
              total        used        free      shared  buff/cache   available
Mem:            125          95          10           0          20          29
Swap:           125           8         117
```

Raw `tools/cap.sh --timeout 900 8G -- cargo build ...` and `10G`/`16G` raw
attempts were aborted by LLVM out-of-memory under `RLIMIT_AS`
(`rustc-LLVM ERROR: out of memory / Allocation failed`; peaks 7,447,596 KB,
9,109,164 KB, 11,308,472 KB). The repository wrapper below was then used; it sets
`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_BUILD_JOBS=1` and `RUST_TEST_THREADS=1`.

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          37          77           0          11          88
Swap:           125          84          40

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_9_product_lattice_wiring
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=88 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
...
running 7 tests
test adapter_maps_shape_only_and_refuses_mismatch_or_malformed_reports ... ok
test decoded_adapter_recognizes_pure_product_and_lowers_through_shared_contract ... ok
test production_emitter_mont_route_uses_lattice_adapter_and_contract ... ok
test v4_derivation_rules_fail_closed_and_validate_shared_contract ... ok
test v4_emission_and_eligibility_validate_against_shared_mont_output_contract ... ok
test v4_typed_report_derives_supported_contracts_and_refuses_uncovered_class ... ok
test wiring_report_lowers_every_recognized_fixture_and_preserves_refusals ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.73s
cap.sh: group=903790 rc=0 sampled_group_peak_rss_kb=233600 max_process_vmhwm_kb=199916 elapsed_s=1.270
```

### 2.2 Emitter unit test (typed refusal through the production helper)

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --lib mont_lattice_preflight
running 1 test
test tools::emit::backend_tests::mont_lattice_preflight_types_a_non_product_operation_refusal ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1365 filtered out; finished in 0.00s
cap.sh: group=903941 rc=0 sampled_group_peak_rss_kb=6165016 max_process_vmhwm_kb=6299324 elapsed_s=116.685
```

### 2.3 Existing/additive suites

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test tools_emit
running 18 tests
test arm_answers_are_byte_identical ... ok
test arm_dev_mode_refuses_a_spent_proof_file ... ok
test bridge_census_is_deterministic ... ok
test bridge_census_keeps_the_referenced_lemma_and_not_an_unrelated_one ... ok
test bridge_census_reports_a_bounded_subset_of_the_bridge ... ok
test fixture_inputs_match_the_live_bench_when_present ... ok
test ix66_markers_are_additive_and_the_normal_answer_is_recovered ... ok
test ix69_slice_falls_back_only_on_a_mathematical_failure ... ok
test ix70_algebraic_close_is_opt_in_and_gated_to_measured_tasks ... ok
test phase_markers_are_removable_and_the_class_is_mechanical ... ok
test phase_mode_is_the_normal_emitter_plus_marks ... ok
test sealed_freeze_verification_end_to_end ... ok
test solver_free_close_defaults_to_the_measured_family_and_operation ... ok
test template_prefix_keeps_everything_when_linenum_exceeds_the_file ... ok
test template_prefix_refuses_a_task_without_locations ... ok
test template_prefix_takes_exactly_the_harness_line_count ... ok
test x86_answers_are_byte_identical ... ok
test x86_dev_mode_refuses_a_sealed_proof_file ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.99s
cap.sh: group=908214 rc=0 sampled_group_peak_rss_kb=298692 max_process_vmhwm_kb=283084 elapsed_s=2.214

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_116_22_mont_calculus
running 5 tests
test committed_dev_corpus_queries_classify_into_operation_and_contract ... ok
test existing_montgomery_constructors_consume_the_shared_product_primitive ... ok
test operation_and_output_contract_are_independent_typed_values ... ok
test shared_core_lowers_all_seven_operations_through_existing_primitives ... ok
test unguarded_recipe_selection_reuses_the_pinned_primitive_recipes ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=908685 rc=0 sampled_group_peak_rss_kb=36300 max_process_vmhwm_kb=36300 elapsed_s=0.420
```

### 2.4 Production emitter plan-only + additive preflight (hermetic fixtures)

```text
$ target/debug/emit --task arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT --query tests/fixtures/t11_118_9/arm/query_montmul_p256_alt.txt --object tests/fixtures/t11_118_9/arm/bignum_montmul_p256_alt.o --theorem BIGNUM_MONTMUL_P256_ALT_CORRECT --dev-object-root tests/fixtures/t11_118_9/arm --plan-only --lattice-preflight
ROUTE_SELECTION basis=conclusion class=montgomery
ROUTE_REASON reason=montgomery idiom=montgomery-word-carry op=mul almost=false product=1..101 reduction=62..101 correction=102..111 rotation=None..None selects=4 interface="t + m*n = 0 (mod 2^64) per word with m = t0*n' (mod 2^64); 2^L*t = x*y (mod p), t < 2*p; correction selects t or t-p"
LATTICE_PREFLIGHT arch=arm task=arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT op=montmul basis=decoded-plan lattice_kind=rectangular sizes=4,4 contract_guard=guarded contract_equality=canonical contract_correction=conditional-subtract obligations=guarded,canonical,bounds,correction local_ir=true quotient_ir=true correction_branches=2
PLAN_ONLY arch=arm task=arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT op=montmul out=unwritten
rc=0

$ target/debug/emit_x86 --task x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT --query tests/fixtures/t11_118_9/x86/query_montmul_p256_alt.txt --object tests/fixtures/t11_118_9/x86/bignum_montmul_p256_alt.o --theorem BIGNUM_MONTMUL_P256_ALT_CORRECT --dev-object-root tests/fixtures/t11_118_9/x86 --plan-only --lattice-preflight
ROUTE_SELECTION basis=conclusion class=montgomery
ROUTE_REASON reason=montgomery-x86 idiom=montgomery-word-carry op=mul product=1..48 reduction=49..149 correction=150..163 rotation=None..None selects=4 interface="t + m*n = 0 (mod 2^64) per word with m = t0*n' (mod 2^64); 2^L*t = x*y (mod p), t < 2*p; correction selects t or t-p"
LATTICE_PREFLIGHT arch=x86 task=x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT op=montmul basis=decoded-plan lattice_kind=rectangular sizes=4,4 contract_guard=guarded contract_equality=canonical contract_correction=conditional-subtract obligations=guarded,canonical,bounds,correction local_ir=true quotient_ir=true correction_branches=2
PLAN_ONLY arch=x86 task=x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT op=montmul out=unwritten
rc=0
```

The integration test additionally asserts that stripping the
`LATTICE_PREFLIGHT` line from the flagged stdout is byte-identical to the
unflagged plan-only stdout (additive flag).

### 2.5 Process checks

```text
$ target/debug/decision_0036_audit --root . --check --git-check
decision_0036_audit: OK modules=45 wired_production=1 wired_shared=1 prototypes=28 diagnostic=15

$ target/debug/todo_index --root . && target/debug/todo_lint --root .
todo_index: wrote research/todo-index.json (2138086 B) and research/todo-index.md (1278989 B); total=3634 open=2070 done=1564 active=115 open_backlog=1955 archive=1564
todo_lint: OK TODO.md=99905 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ target/debug/receipt_lint research/receipts
REFUSED receipts/t11_137_intake_and_montmul_width_regression.md
  5: [uncommitted-claim] Branch: `staging` (base HEAD `c9902a96`, working tree left uncommitted for
receipt_lint: 1 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The one `receipt_lint` offender is the pre-existing
`t11_137_intake_and_montmul_width_regression.md` (outside this task); this receipt
is accepted by the lint.

## 3. Changed files (working tree; not committed/pushed)

```text
M  TODO.md
M  research/decisions/0036-no-new-standalone-prototype-until-wired.md
M  research/todo-index.json
M  research/todo-index.md
M  src/tools/arith_derive/mod.rs
M  src/tools/arith_derive/product_lattice_bridge.rs
M  src/tools/emit.rs
M  src/tools/product_lattice.rs
M  src/tools/reserve_scope.rs
M  tests/t11_118_9_product_lattice_wiring.rs
A  tests/fixtures/t11_118_9/arm/bignum_montmul_p256_alt.o
A  tests/fixtures/t11_118_9/arm/query_montmul_p256_alt.txt
A  tests/fixtures/t11_118_9/x86/bignum_montmul_p256_alt.o
A  tests/fixtures/t11_118_9/x86/query_montmul_p256_alt.txt
A  research/receipts/t11_118_9_production_wiring.md
```

## 4. Open items / honest status

- **Rule:** documented in decision 0036 and enforced by this receipt, tests, and
  `decision_0036_audit` (`OK`). The TODO item remains open because one exact
  blocker remains.
- **Remaining blocker:** the source-text product-lattice recogniser requires a
  pure product phase and cannot directly recognise mixed product/reduction
  Montgomery routines; the production emitter lowers their decoded plan shape
  through the same typed adapter and shared `MontOutputContract` and records
  `basis=decoded-plan`. A generic product-phase splitter is the next integration
  step.
- **OCaml bridges:** deliberate separation recorded in decision 0036 with exact
  blockers and migration plan; files untouched.
- **No kernel/row-speed claim:** this is production wiring and shared-contract
  validation; it does not claim a new kernel-checked row or a sealed capture
  speed-up.
- **No commit/push:** all edits left in the working tree for the orchestrator.

## Review correction — 2026-12-23 intake

This work is relabelled **preflight/cross-check**, not production wiring: with
`--lattice-preflight` off output is unchanged; the source recogniser refuses
real interleaved routines and the shape comes from the decoded plan. Do NOT
build the product/reduction splitter: the exact modular-closure solve (T11.137.2)
makes it unnecessary, and if it fails it names exactly what information a
splitter would have to add. `emit.rs` changed, so refreeze once before any
sealed run after solver work lands. The recorded blocker and counts above are
unchanged.
