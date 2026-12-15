# XCII.648 — residual-driven required-relationship discovery (T11.102.8 / T11.101.13)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- HEAD: `8d1205a2a16cd14238cc4d8ebf670776ed7a8034`
- Date: 2026-12-15

## Deliverable

From an out-of-span residual, name the deterministic inclusion-minimal set of new
certified relationships that makes the target derivable.

### API (`src/tools/arith_derive/linear_certificate.rs`)

- `required_relationships_with_context_and_budgets(facts, target, context, budgets)`
- `required_relationships_with_budgets(facts, target, budgets)`
- `required_relationships_with_context(facts, target, context)`
- `required_relationships(facts, target)`
- `RequiredRelationships { obstruction, relationships, trace, is_minimal }`
- `RequiredRelationship { atom, relation }` with `render()` -> `atom = 0`
- `RequiredRelationshipStep { step, witness, chosen_atom, relationship, facts_after, retained_after_minimisation }`

The discovery loop takes the first sorted support atom of the exact obstruction
witness not already added, adds its unit relation `atom = 0`, and repeats until
the target is in span. A deterministic deletion pass removes any relationship
whose removal keeps the target in span; `is_minimal` is verified from scratch by
re-checking that the augmented system derives the target and that removing any
single relationship leaves it out of span.

### Residual bridge (`src/tools/arith_derive/defect.rs`)

- `AlgebraicResidual::required_relationships(&self, facts, context, budgets)`
- `required_relationships_for_fact_set(facts, target, context, budgets)`
- `required_relationships_for_residual(facts, residual, context, budgets)`

The bridge converts facts and residual via `linear_form_of_relation`, returning
typed `ObstructionRefusal` outside the QQ linear fragment or on a budget stop.

### Files changed

- `src/tools/arith_derive/linear_certificate.rs`
- `src/tools/arith_derive/defect.rs`
- `src/tools/arith_derive/mod.rs` (exports)
- `tests/required_relationships.rs` (new)
- generated `research/axis-a/current-emission.csv`, `research/axis-a/evidence-dimensions.csv`
  via the sanctioned tools
- generated `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`
  via `python3 tools/research_dashboard.py`
- `research/receipts/xcii648-required-relationships.md` (this receipt)

## Validation (actual verbatim output)

### `free -g`

```text
               total        used        free      shared  buff/cache   available
Mem:             125          26          83           0          17          99
Swap:            125          69          55
```

### `tools/cap.sh 12G -- cargo test --offline --test required_relationships -- --nocapture`

```text
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.19s
     Running tests/required_relationships.rs (target/debug/deps/required_relationships-d465146a4b3c7f90)

running 6 tests
test a_budget_stop_propagates_as_a_typed_obstruction_refusal ... ok
empty-facts: required count=1 class=MissingMachineStateRelation rule=structural:atom-absent-from-facts:y is_minimal=true
empty-facts: initial witness=v = 1 * y; e^T v = 1
empty-facts: relationships=["y = 0"]
empty-facts: trace step=1 support=["y"] chosen=Some("y") relation=y = 0 facts_after=1 retained=true witness=v = 1 * y; e^T v = 1
synthetic: required count=1 class=MissingMachineStateRelation rule=structural:atom-absent-from-facts:y is_minimal=true
empty-facts: augmented in_span=true
synthetic: initial witness=v = 1 * y; e^T v = 1
empty-facts: removal index=0 relation=y = 0 in_span=false
synthetic: relationships=["y = 0"]
empty-facts: all single removals out of span=yes
synthetic: trace step=1 support=["y"] chosen=Some("y") relation=y = 0 facts_after=2 retained=true witness=v = 1 * y; e^T v = 1
synthetic: augmented in_span=true
synthetic: removal index=0 relation=y = 0 in_span=false
synthetic: all single removals out of span=yes
defect-bridge: required count=1 class=MissingMachineStateRelation rule=structural:atom-absent-from-facts:y is_minimal=true
defect-bridge: initial witness=v = 1 * y; e^T v = 1
defect-bridge: relationships=["y = 0"]
defect-bridge: trace step=1 support=["y"] chosen=Some("y") relation=y = 0 facts_after=2 retained=true witness=v = 1 * y; e^T v = 1
defect-bridge: removal index=0 relation=y = 0 in_span=false
defect-bridge: all single removals out of span=yes
test an_in_span_target_returns_none_without_relationships ... ok
test the_defect_residual_bridge_refuses_relations_outside_the_linear_fragment ... ok
test empty_facts_and_nonzero_target_requests_a_unit_relationship ... ok
test a_tiny_out_of_span_residual_names_its_minimal_required_relationship ... ok
test the_defect_residual_bridge_calls_the_new_api_and_records_relationships ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=4117883 rc=0 sampled_group_peak_rss_kb=27292 max_process_vmhwm_kb=110216
```

### `tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib the_montmul_system_without_the_net_top_rows_has_an_exact_missing_relation_witness -- --nocapture`

```text
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 10s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-964c4588c0abe3e1)

running 1 test
montmul dropped net-top obstruction: class=MissingMachineStateRelation rule=structural:atom-absent-from-facts:acarry_0_7 support=["acarry_0_7"]
montmul required: count=19 class=MissingMachineStateRelation rule=structural:atom-absent-from-facts:acarry_0_7 is_minimal=true
montmul initial witness: v = 1/13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096 * acarry_0_7; e^T v = 1
montmul required atoms: ["acarry_0_7 = 0", "acarry_1_7 = 0", "acarry_2_7 = 0", "acarry_3_7 = 0", "add_3_7 = 0", "borrow_0_7 = 0", "borrow_1_7 = 0", "borrow_2_7 = 0", "borrow_3_7 = 0", "borrow_0_6 = 0", "acarry_0_6 = 0", "acarry_1_5 = 0", "acarry_2_6 = 0", "q_3 = 0", "add_0_6 = 0", "borrow_1_5 = 0", "borrow_2_6 = 0", "add_1_6 = 0", "borrow_3_6 = 0"]
montmul trace step=1 support=["acarry_0_7"] chosen=Some("acarry_0_7") relation=acarry_0_7 = 0 facts_after=117 retained=true
montmul trace step=2 support=["acarry_1_7"] chosen=Some("acarry_1_7") relation=acarry_1_7 = 0 facts_after=118 retained=true
montmul trace step=3 support=["acarry_2_7"] chosen=Some("acarry_2_7") relation=acarry_2_7 = 0 facts_after=119 retained=true
montmul trace step=4 support=["acarry_3_7"] chosen=Some("acarry_3_7") relation=acarry_3_7 = 0 facts_after=120 retained=true
montmul trace step=5 support=["add_3_7"] chosen=Some("add_3_7") relation=add_3_7 = 0 facts_after=121 retained=true
montmul trace step=6 support=["borrow_0_7"] chosen=Some("borrow_0_7") relation=borrow_0_7 = 0 facts_after=122 retained=true
montmul trace step=7 support=["borrow_1_7"] chosen=Some("borrow_1_7") relation=borrow_1_7 = 0 facts_after=123 retained=true
montmul trace step=8 support=["borrow_2_7"] chosen=Some("borrow_2_7") relation=borrow_2_7 = 0 facts_after=124 retained=true
montmul trace step=9 support=["borrow_3_7"] chosen=Some("borrow_3_7") relation=borrow_3_7 = 0 facts_after=125 retained=true
montmul trace step=10 support=["borrow_0_1", "borrow_0_2", "borrow_0_3", "borrow_0_4", "borrow_0_5", "borrow_0_6", "pcb_1_0", "ph_1_0", "prod_1_0", "pt_1_0"] chosen=Some("borrow_0_1") relation=borrow_0_1 = 0 facts_after=126 retained=false
montmul trace step=11 support=["borrow_0_2", "borrow_0_3", "borrow_0_4", "borrow_0_5", "borrow_0_6", "pcb_2_0", "ph_2_0", "prod_2_0", "pt_2_0"] chosen=Some("borrow_0_2") relation=borrow_0_2 = 0 facts_after=127 retained=false
montmul trace step=12 support=["borrow_0_3", "borrow_0_4", "borrow_0_5", "borrow_0_6", "pcb_3_0", "ph_3_0", "prod_3_0", "pt_3_0"] chosen=Some("borrow_0_3") relation=borrow_0_3 = 0 facts_after=128 retained=false
montmul trace step=13 support=["borrow_0_4", "borrow_0_5", "borrow_0_6", "pca_3_1", "pcarry_3_1", "pcb_3_1", "ph_3_0", "prod_3_0", "pt_3_1"] chosen=Some("borrow_0_4") relation=borrow_0_4 = 0 facts_after=129 retained=false
montmul trace step=14 support=["borrow_0_5", "borrow_0_6", "pca_3_1", "pca_3_2", "pcarry_3_1", "pcarry_3_2", "pcb_3_2", "ph_3_0", "prod_3_0", "pt_3_2"] chosen=Some("borrow_0_5") relation=borrow_0_5 = 0 facts_after=130 retained=false
montmul trace step=15 support=["borrow_0_6", "pca_3_1", "pca_3_2", "pca_3_3", "pcarry_3_1", "pcarry_3_2", "pcarry_3_3", "pcb_3_3", "ph_3_0", "prod_3_0", "pt_3_3"] chosen=Some("borrow_0_6") relation=borrow_0_6 = 0 facts_after=131 retained=true
montmul trace step=16 support=["acarry_0_4", "acarry_0_5", "acarry_0_6", "q_0"] chosen=Some("acarry_0_4") relation=acarry_0_4 = 0 facts_after=132 retained=false
montmul trace step=17 support=["acarry_0_5", "acarry_0_6", "add_0_4", "add_0_5", "borrow_1_4", "q_0"] chosen=Some("acarry_0_5") relation=acarry_0_5 = 0 facts_after=133 retained=false
montmul trace step=18 support=["acarry_0_6", "add_0_4", "add_0_6", "borrow_1_4", "borrow_1_5", "q_0"] chosen=Some("acarry_0_6") relation=acarry_0_6 = 0 facts_after=134 retained=true
montmul trace step=19 support=["add_0_4", "borrow_1_4", "borrow_1_5", "borrow_1_6", "q_0"] chosen=Some("add_0_4") relation=add_0_4 = 0 facts_after=135 retained=false
montmul trace step=20 support=["acarry_1_5", "acarry_1_6", "q_1"] chosen=Some("acarry_1_5") relation=acarry_1_5 = 0 facts_after=136 retained=true
montmul trace step=21 support=["acarry_1_6", "add_1_5", "add_1_6", "borrow_2_5", "q_1"] chosen=Some("acarry_1_6") relation=acarry_1_6 = 0 facts_after=137 retained=false
montmul trace step=22 support=["add_1_5", "borrow_2_5", "borrow_2_6", "q_1"] chosen=Some("add_1_5") relation=add_1_5 = 0 facts_after=138 retained=false
montmul trace step=23 support=["acarry_2_6", "q_2"] chosen=Some("acarry_2_6") relation=acarry_2_6 = 0 facts_after=139 retained=true
montmul trace step=24 support=["add_2_6", "borrow_3_6", "q_2"] chosen=Some("add_2_6") relation=add_2_6 = 0 facts_after=140 retained=false
montmul trace step=25 support=["q_3"] chosen=Some("q_3") relation=q_3 = 0 facts_after=141 retained=true
montmul trace step=26 support=["borrow_1_2", "borrow_1_3", "borrow_1_4", "borrow_1_5", "borrow_1_6", "qh_1", "qprod_1"] chosen=Some("borrow_1_2") relation=borrow_1_2 = 0 facts_after=142 retained=false
montmul trace step=27 support=["borrow_2_3", "borrow_2_4", "borrow_2_5", "borrow_2_6", "qh_2", "qprod_2"] chosen=Some("borrow_2_3") relation=borrow_2_3 = 0 facts_after=143 retained=false
montmul trace step=28 support=["borrow_3_4", "borrow_3_5", "borrow_3_6", "qh_3", "qprod_3"] chosen=Some("borrow_3_4") relation=borrow_3_4 = 0 facts_after=144 retained=false
montmul trace step=29 support=["borrow_1_3", "borrow_1_4", "borrow_1_5", "borrow_1_6", "pcb_3_0", "ph_3_0", "prod_3_0", "pt_3_0", "sub_0_3"] chosen=Some("borrow_1_3") relation=borrow_1_3 = 0 facts_after=145 retained=false
montmul trace step=30 support=["add_0_5", "borrow_1_5", "borrow_1_6", "pca_3_1", "pca_3_2", "pcarry_3_1", "pcarry_3_2", "pcb_3_2", "ph_3_0", "prod_3_0", "pt_3_2", "sub_0_5"] chosen=Some("add_0_5") relation=add_0_5 = 0 facts_after=146 retained=false
montmul trace step=31 support=["add_0_6", "borrow_1_6", "pca_3_1", "pca_3_2", "pca_3_3", "pcarry_3_1", "pcarry_3_2", "pcarry_3_3", "pcb_3_3", "ph_3_0", "prod_3_0", "pt_3_3", "sub_0_6"] chosen=Some("add_0_6") relation=add_0_6 = 0 facts_after=147 retained=true
montmul trace step=32 support=["borrow_1_5", "borrow_1_6", "q_1", "sub_1_5"] chosen=Some("borrow_1_5") relation=borrow_1_5 = 0 facts_after=148 retained=true
montmul trace step=33 support=["borrow_1_4", "borrow_2_4", "borrow_2_5", "borrow_2_6", "q_1", "sub_1_4", "sub_1_5"] chosen=Some("borrow_1_4") relation=borrow_1_4 = 0 facts_after=149 retained=false
montmul trace step=34 support=["borrow_2_4", "borrow_2_5", "borrow_2_6", "qh_3", "qprod_3", "sub_2_4"] chosen=Some("borrow_2_4") relation=borrow_2_4 = 0 facts_after=150 retained=false
montmul trace step=35 support=["borrow_2_6", "q_2", "sub_2_6"] chosen=Some("borrow_2_6") relation=borrow_2_6 = 0 facts_after=151 retained=true
montmul trace step=36 support=["add_1_6", "borrow_1_6", "q_2", "sub_1_6", "sub_2_6"] chosen=Some("add_1_6") relation=add_1_6 = 0 facts_after=152 retained=true
montmul trace step=37 support=["borrow_2_5", "borrow_3_5", "borrow_3_6", "q_2", "sub_2_5", "sub_2_6"] chosen=Some("borrow_2_5") relation=borrow_2_5 = 0 facts_after=153 retained=false
montmul trace step=38 support=["borrow_3_5", "borrow_3_6", "sub_3_5"] chosen=Some("borrow_3_5") relation=borrow_3_5 = 0 facts_after=154 retained=false
montmul trace step=39 support=["borrow_3_6", "sub_3_6"] chosen=Some("borrow_3_6") relation=borrow_3_6 = 0 facts_after=155 retained=true
montmul augmented in_span=true
montmul removal index=0 relation=acarry_0_7 = 0 in_span=false
montmul removal index=1 relation=acarry_1_7 = 0 in_span=false
montmul removal index=2 relation=acarry_2_7 = 0 in_span=false
montmul removal index=3 relation=acarry_3_7 = 0 in_span=false
montmul removal index=4 relation=add_3_7 = 0 in_span=false
montmul removal index=5 relation=borrow_0_7 = 0 in_span=false
montmul removal index=6 relation=borrow_1_7 = 0 in_span=false
montmul removal index=7 relation=borrow_2_7 = 0 in_span=false
montmul removal index=8 relation=borrow_3_7 = 0 in_span=false
montmul removal index=9 relation=borrow_0_6 = 0 in_span=false
montmul removal index=10 relation=acarry_0_6 = 0 in_span=false
montmul removal index=11 relation=acarry_1_5 = 0 in_span=false
montmul removal index=12 relation=acarry_2_6 = 0 in_span=false
montmul removal index=13 relation=q_3 = 0 in_span=false
montmul removal index=14 relation=add_0_6 = 0 in_span=false
montmul removal index=15 relation=borrow_1_5 = 0 in_span=false
montmul removal index=16 relation=borrow_2_6 = 0 in_span=false
montmul removal index=17 relation=add_1_6 = 0 in_span=false
montmul removal index=18 relation=borrow_3_6 = 0 in_span=false
montmul all single removals out of span: yes
test tools::arith_derive::linear_certificate::tests::the_montmul_system_without_the_net_top_rows_has_an_exact_missing_relation_witness ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1022 filtered out; finished in 2.00s

cap.sh: group=4103333 rc=0 sampled_group_peak_rss_kb=4383616 max_process_vmhwm_kb=4703320
```

### `tools/cap.sh 12G -- cargo test --offline --lib arith`

```text
    Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-964c4588c0abe3e1)

running 382 tests
test tools::arith_derive::accumulator::tests::an_outside_fragment_component_is_refused_for_fallback ... ok
test tools::arith_derive::branch::tests::a_branch_after_inc_is_refused_by_name ... ok
test tools::arith_derive::accumulator::tests::a_non_unit_denominator_is_refused_for_fallback ... ok
test tools::arith_derive::branch::tests::a_branch_with_no_producer_is_refused_by_name ... ok
test tools::arith_derive::branch::tests::a_candidate_without_evidence_is_refused ... ok
test tools::arith_derive::branch::tests::a_checked_branch_binds_the_five_items ... ok
test tools::arith_derive::branch::tests::a_compare_that_does_not_write_the_read_flag_is_refused ... ok
test tools::arith_derive::branch::tests::a_self_compare_cannot_take_the_inequality_edge ... ok
test tools::arith_derive::accumulator::tests::the_identity_has_the_constant_solver_coefficients ... ok
test tools::arith_derive::branch::tests::a_self_compare_may_fall_through_the_inequality_edge ... ok
test tools::arith_derive::branch::tests::a_sub_jbe_pair_yields_the_general_branch_fact ... ok
test tools::arith_derive::branch::tests::a_tampered_statement_digest_is_refused ... ok
test tools::arith_derive::branch::tests::a_test_jne_pair_yields_a_relation_fact ... ok
test tools::arith_derive::accumulator::tests::the_linear_certificate_finder_solves_the_production_system ... ok
test tools::arith_derive::branch::tests::an_undefined_comparison_is_refused ... ok
test tools::arith_derive::branch::tests::evidence_about_another_predicate_is_refused ... ok
test tools::arith_derive::branch::tests::an_unmodelled_instruction_before_the_branch_is_refused_by_name ... ok
test tools::arith_derive::branch::tests::no_candidate_splits_into_two_paths ... ok
test tools::arith_derive::branch::tests::non_compare_and_non_conditional_forms_are_refused ... ok
test tools::arith_derive::branch::tests::not_taken_edge_continues_on_the_complement ... ok
test tools::arith_derive::branch::tests::taken_edge_continues_on_the_predicate ... ok
test tools::arith_derive::branch::tests::the_branch_target_resolves_without_an_architecture_name ... ok
test tools::arith_derive::branch::tests::the_compare_frame_exposes_the_flag_and_operand_facts ... ok
test tools::arith_derive::branch::tests::the_compare_frame_refuses_a_non_conditional_branch ... ok
test tools::arith_derive::branch::tests::the_scan_skips_flag_neutral_instructions ... ok
test tools::arith_derive::branch::tests::the_stream_yields_one_outcome_per_conditional_branch ... ok
test tools::arith_derive::branch::tests::the_x86_and_arm_certificates_name_the_same_relation ... ok
test tools::arith_derive::branch::tests::width_suffixed_mnemonics_resolve ... ok
test tools::arith_derive::certification::tests::a_fully_matching_checked_object_is_admitted_and_retained ... ok
test tools::arith_derive::certification::tests::a_kernel_witness_for_another_relation_is_refused ... ok
test tools::arith_derive::certification::tests::a_machine_semantic_certificate_counts_as_an_accepted_proof ... ok
test tools::arith_derive::certification::tests::a_publicly_constructed_label_is_only_a_candidate ... ok
test tools::arith_derive::certification::tests::a_relation_bound_candidate_is_still_only_a_candidate ... ok
test tools::arith_derive::certification::tests::a_recorded_kernel_witness_promotes_to_a_certified_derivation ... ok
test tools::arith_derive::certification::tests::a_relation_only_candidate_adopts_the_verified_object ... ok
test tools::arith_derive::certification::tests::a_rust_only_replay_is_below_certified ... ok
test tools::arith_derive::certification::tests::a_tampered_kernel_digest_is_refused ... ok
test tools::arith_derive::certification::tests::a_witness_cannot_be_reused_for_a_different_certificate ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_certificate_cannot_promote_a_label_claiming_another ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_context_cannot_promote_a_label_claiming_another ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_relation_cannot_promote_another ... ok
test tools::arith_derive::certification::tests::a_witness_from_the_wrong_checker_is_refused ... ok
test tools::arith_derive::certification::tests::an_admitted_theorem_counts_as_both ... ok
test tools::arith_derive::certification::tests::an_admission_witness_is_checked_at_promotion ... ok
test tools::arith_derive::certification::tests::an_algebraic_certified_derivation_counts_as_a_discovery_but_not_a_proof ... ok
test tools::arith_derive::certification::tests::an_unbound_candidate_cannot_be_promoted ... ok
test tools::arith_derive::certification::tests::candidate_is_below_replayed_is_below_certified_is_below_machine_semantic_is_below_admitted ... ok
test tools::arith_derive::certification::tests::an_unknown_kernel_theorem_is_refused ... ok
test tools::arith_derive::certification::tests::relation_digest_is_pinned_to_the_canonical_encoding ... ok
test tools::arith_derive::certification::tests::relation_digest_does_not_move_with_term_order_or_debug ... ok
test tools::arith_derive::certification::tests::relation_digests_are_canonical_and_distinguishing ... ok
test tools::arith_derive::certification::tests::the_committed_conservation_digests_match_the_embedded_constants ... ok
test tools::arith_derive::certification::tests::the_metrics_are_distinct_dimensions ... ok
test tools::arith_derive::certification::tests::tokens_round_trip ... ok
test tools::arith_derive::certification::tests::the_certification_ladder_accumulates_evidence_without_a_checker_mismatch ... ok
test tools::arith_derive::coarsen::tests::the_lattice_prefixes_are_ordered ... ok
test tools::arith_derive::destination::tests::the_coarse_signature_ignores_register_names ... ok
test tools::arith_derive::eliminate::tests::a_cmp_operand_swap_with_the_inverted_branch_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_flat_copy_body_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_clobbered_pointer_base_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_bound_clobbered_inside_the_outer_loop_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_bound_clobbered_inside_the_loop_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_missing_loop_back_branch_refuses_the_muladd_const_plan ... ok
test tools::arith_derive::eliminate::tests::a_missing_pointer_induction_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_counter_stepped_outside_the_tail_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_malformed_unrolled_copy_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_mov_only_body_refuses_the_muladd_const_plan ... ok
test tools::arith_derive::eliminate::tests::a_modulus_aliasing_the_destination_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_mov_to_the_base_only_operand_is_not_an_rmw_add ... ok
test tools::arith_derive::eliminate::tests::a_mov_prefix_and_an_immediate_add_are_recognised ... ok
test tools::arith_derive::eliminate::tests::a_non_below_loop_branch_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partial_width_limb_load_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_non_rdx_rax_low_half_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partial_width_limb_store_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_reused_counter_register_selects_the_nested_loop_pair ... ok
test tools::arith_derive::eliminate::tests::a_reused_counter_label_is_recovered_from_the_outer_loop_induction ... ok
test tools::arith_derive::eliminate::tests::a_reused_counter_register_without_nesting_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_second_memory_write_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_second_destination_store_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_separate_add_is_recognised_as_the_x86_pointer_post_increment ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_montredc_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_stream_without_the_shifted_store_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_stream_without_the_outer_loop_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_muladd_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_w_width_limb_access_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_adc_consumer_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_shift_amount_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_stride_limb_access_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_stride_limb_load_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_carry_source_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_outer_branch_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_partially_unrolled_muladd_body_is_accepted ... ok
test tools::arith_derive::eliminate::tests::an_indexed_arm_store_is_not_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::an_arm_stream_with_a_base_only_store_still_refuses_the_indexed_store ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_breaks_the_two_operand_chain ... ok
test tools::arith_derive::eliminate::tests::an_off_by_one_loop_bound_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_to_the_montgomery_inverse_refuses_the_plan ... ok
test tools::arith_derive::eliminate::tests::an_inverted_inner_branch_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::an_inner_index_sum_that_misses_the_destination_is_refused ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_to_the_multiplier_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_x86_pure_write_does_not_read_its_destination ... ok
test tools::arith_derive::eliminate::tests::an_x86_two_operand_alu_form_reads_its_destination ... ok
test tools::arith_derive::eliminate::tests::consuming_rax_as_the_high_word_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::the_arm_repeated_source_still_marks_the_destination_read ... ok
test tools::arith_derive::eliminate::tests::the_arm_inner_loads_are_not_parsed_as_x86_memory ... ok
test tools::arith_derive::eliminate::tests::the_arm_indexed_store_derives_a_zero_positional_offset ... ok
test tools::arith_derive::eliminate::tests::an_independent_mov_rescheduled_across_the_counter_clear_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_refuses_a_second_destination_store ... ok
test tools::arith_derive::eliminate::tests::the_montredc_plan_is_decoded_from_the_step_stream ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_accepts_the_single_store_footprint ... ok
test tools::arith_derive::eliminate::tests::the_jb_alias_jc_is_accepted_by_the_muladd_decoder ... ok
test tools::arith_derive::eliminate::tests::the_montredc_equivalent_carry_clear_branch_form_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_x86_base_only_inner_load_has_no_index ... ok
test tools::arith_derive::eliminate::tests::the_muladd_decoder_refuses_a_stride_mismatch ... ok
test tools::arith_derive::eliminate::tests::the_x86_indexed_inner_load_exposes_its_base_index_and_scale ... ok
test tools::arith_derive::eliminate::tests::the_muladd_const_plan_is_decoded_from_the_step_stream ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_refuses_an_unexpected_memory_write ... ok
test tools::arith_derive::eliminate::tests::the_two_operand_address_sequence_builds_the_same_lea_pointer ... ok
test tools::arith_derive::eliminate::tests::the_multiplier_is_read_from_the_seeding_mov ... ok
test tools::arith_derive::eliminate::tests::the_x86_memory_parser_ignores_displacement_and_rejects_other_forms ... ok
test tools::arith_derive::eliminate::tests::the_x86_pointer_stride_rmw_footprint_is_decoded ... ok
test tools::arith_derive::eliminate::tests::the_x86_zeroing_idiom_is_a_pure_write_for_the_carried_scan ... ok
test tools::arith_derive::exit_frame::tests::a_register_first_written_by_the_first_step_has_no_fact ... ok
test tools::arith_derive::exit_frame::tests::a_register_first_written_at_step_four_is_stable_to_s4 ... ok
test tools::arith_derive::exit_frame::tests::a_never_written_register_is_stable_to_the_final_state ... ok
test tools::arith_derive::exit_frame::tests::a_two_operand_imul_is_not_a_two_word_product ... ok
test tools::arith_derive::exit_frame::tests::an_empty_exit_range_is_refused ... ok
test tools::arith_derive::exit_frame::tests::an_unsupported_exit_instruction_is_a_named_refusal ... ok
test tools::arith_derive::exit_frame::tests::mentioned_registers_reads_memory_operand_bases_and_indices ... ok
test tools::arith_derive::exit_frame::tests::stability_facts_cover_both_unchanged_and_written_registers ... ok
test tools::arith_derive::exit_frame::tests::the_reference_exit_writes_and_leaves_the_expected_registers ... ok
test tools::arith_derive::exit_frame::tests::the_store_and_shifts_are_located_structurally ... ok
test tools::arith_derive::exit_frame::tests::the_reference_product_is_the_decoded_mulq ... ok
test tools::arith_derive::exit_frame::tests::the_store_step_is_derived_from_its_decoded_index ... ok
test tools::arith_derive::flags::tests::adc_reads_and_writes_cf_and_also_writes_of ... ok
test tools::arith_derive::flags::tests::add_sub_neg_write_of_as_well_as_cf ... ok
test tools::arith_derive::flags::tests::branch_conditions_decode_and_negate ... ok
test tools::arith_derive::flags::tests::inc_dec_write_of_and_leave_cf_alone ... ok
test tools::arith_derive::flags::tests::logical_forms_clear_cf_and_of ... ok
test tools::arith_derive::flags::tests::memory_operands_have_structural_identity ... ok
test tools::arith_derive::flags::tests::mulx_touches_no_flags_and_mul_defines_cf_of ... ok
test tools::arith_derive::flags::tests::operand_widths_are_decoded_and_not_fixed_at_64 ... ok
test tools::arith_derive::flags::tests::shifts_define_cf_and_leave_of_undefined ... ok
test tools::arith_derive::flags::tests::unknown_and_width_suffixed_mnemonics ... ok
test tools::arith_derive::fold::tests::a_clobber_on_an_arm_that_cannot_reach_the_use_is_not_a_clobber ... ok
test tools::arith_derive::fold::tests::a_cofactor_without_a_preservation_certificate_is_refused ... ok
test tools::arith_derive::fold::tests::a_conditional_clobber_reachable_from_the_use_is_refused ... ok
test tools::arith_derive::fold::tests::a_destination_array_mismatch_is_refused ... ok
test tools::arith_derive::fold::tests::a_clobbered_exponent_is_refused ... ok
test tools::arith_derive::fold::tests::a_common_positional_factor_is_normalised ... ok
test tools::arith_derive::fold::tests::a_forward_shifted_store_is_refused ... ok
test tools::arith_derive::fold::tests::a_loop_variant_value_is_refused_as_a_coefficient ... ok
test tools::arith_derive::fold::tests::a_misroled_store_pair_is_refused ... ok
test tools::arith_derive::fold::tests::a_general_ratio_carried_pair_uses_the_weighted_correction ... ok
test tools::arith_derive::fold::tests::a_non_constant_cofactor_is_refused ... ok
test tools::arith_derive::fold::tests::a_product_without_a_variant_factor_is_refused ... ok
test tools::arith_derive::fold::tests::a_positional_product_factors_out_its_invariant_cofactor ... ok
test tools::arith_derive::fold::tests::a_shift_that_does_not_carry_is_refused ... ok
test tools::arith_derive::fold::tests::a_ratio_b_carry_pair_telescopes_geometrically ... ok
test tools::arith_derive::fold::tests::a_second_shared_boundary_from_one_equation_is_not_eliminated ... ok
test tools::arith_derive::fold::tests::a_top_word_store_on_another_array_is_refused ... ok
test tools::arith_derive::fold::tests::a_store_reload_pair_is_summed_positionally ... ok
test tools::arith_derive::fold::tests::a_variant_cofactor_is_refused ... ok
test tools::arith_derive::fold::tests::a_true_carried_value_still_telescopes ... ok
test tools::arith_derive::fold::tests::a_unit_carried_pair_is_not_the_plain_difference ... ok
test tools::arith_derive::fold::tests::an_index_clobbered_before_the_access_is_refused ... ok
test tools::arith_derive::fold::tests::a_unit_carried_pair_with_unit_radix_is_the_plain_difference ... ok
test tools::arith_derive::fold::tests::an_outer_sum_without_a_contribution_is_refused ... ok
test tools::arith_derive::fold::tests::an_undecoded_factor_is_refused ... ok
test tools::arith_derive::fold::tests::an_unclosable_top_carry_is_named ... ok
test tools::arith_derive::fold::tests::a_fold_substitutes_into_a_composed_outer_body ... ok
test tools::arith_derive::fold::tests::the_conditional_source_block_composes_both_paths ... ok
test tools::arith_derive::fold::tests::the_conditional_source_block_is_encoded ... ok
test tools::arith_derive::fold::tests::the_discovered_fold_is_labelled_at_its_construction_site ... ok
test tools::arith_derive::fold::tests::the_guarded_source_prefix_is_a_positional_sum ... ok
test tools::arith_derive::fold::tests::an_outer_body_that_does_not_read_the_fold_exit_is_refused ... ok
test tools::arith_derive::fold::tests::the_loop_carried_frame_identifies_the_next_pass_reload ... ok
test tools::arith_derive::fold::tests::the_modulus_is_a_coefficient_indeterminate ... ok
test tools::arith_derive::fold::tests::the_multiplier_is_invariant_across_the_inner_loop ... ok
test tools::arith_derive::fold::tests::the_positional_correspondence_is_decoded ... ok
test tools::arith_derive::fold::tests::the_inner_exit_elimination_names_the_cross_weighting_block ... ok
test tools::arith_derive::fold::tests::the_outer_ratio_b_sum_forms_n_times_q ... ok
test tools::arith_derive::fold::tests::the_top_carry_is_closed_where_a_relation_licenses_it ... ok
test tools::arith_derive::fold::tests::the_scoped_power_aligns_the_weighted_exit_for_exact_elimination ... ok
test tools::arith_derive::fold::tests::the_shift_frame_derives_the_ratio_b_store_equation ... ok
test tools::arith_derive::fold::tests::the_top_word_store_cancels_the_outer_exit_term ... ok
test tools::arith_derive::fold::tests::the_top_word_store_completes_the_successor ... ok
test tools::arith_derive::fold::tests::two_named_parameters_do_not_collapse ... ok
test tools::arith_derive::fold::tests::two_independent_moduli_do_not_collapse ... ok
test tools::arith_derive::fold::tests::univariate_projections_refuse_a_multivariate_coefficient ... ok
test tools::arith_derive::frame::tests::a_non_affine_counter_is_refused_by_name ... ok
test tools::arith_derive::frame::tests::a_non_unit_counter_is_refused_by_name ... ok
test tools::arith_derive::induction::tests::a_missing_obligation_is_refused ... ok
test tools::arith_derive::induction::tests::a_permuted_context_still_routes_to_the_exit ... ok
test tools::arith_derive::induction::tests::an_ambiguous_obligation_is_refused ... ok
test tools::arith_derive::induction::tests::an_unidentifiable_proof_state_is_refused ... ok
test tools::arith_derive::frame::tests::a_store_whose_base_does_not_advance_is_refused_by_name ... ok
test tools::arith_derive::frame::tests::an_overwritten_argument_register_is_not_an_invariant ... ok
test tools::arith_derive::frame::tests::the_counter_advances_by_one_in_the_prologue ... ok
test tools::arith_derive::induction::tests::the_padown_contract_names_the_exit_last ... ok
test tools::arith_derive::induction::tests::the_proof_state_identifies_each_premise_by_content ... ok
test tools::arith_derive::frame::tests::the_pointer_successor_renders_a_checkable_fact ... ok
test tools::arith_derive::frame::tests::the_store_frame_is_the_decoded_rmw_address ... ok
test tools::arith_derive::inner_addend::tests::a_lea_naming_memory_is_not_a_load_into_the_accumulator ... ok
test tools::arith_derive::inner_addend::tests::a_load_into_the_accumulator_carries_a_memory_addend ... ok
test tools::arith_derive::inner_addend::tests::a_load_that_still_stores_at_the_end_is_loads_destination ... ok
test tools::arith_derive::inner_addend::tests::a_loop_with_neither_access_is_refused_by_name ... ok
test tools::arith_derive::inner_addend::tests::a_read_modify_write_store_emits_the_accumulator ... ok
test tools::arith_derive::frame::tests::the_destination_pointer_advances_by_the_decoded_stride ... ok
test tools::arith_derive::inner_addend::tests::a_source_operand_load_does_not_count_as_the_destination ... ok
test tools::arith_derive::inner_addend::tests::a_store_of_the_accumulator_at_the_end_has_no_addend ... ok
test tools::arith_derive::inner_addend::tests::adding_a_source_operand_accumulates_from_the_source_frame ... ok
test tools::arith_derive::frame::tests::the_pointer_successor_is_derived_with_the_store_frame ... ok
test tools::arith_derive::inner_addend::tests::adding_the_destination_limb_accumulates_from_the_destination_frame ... ok
test tools::arith_derive::inner_addend::tests::an_out_of_range_instruction_index_is_refused_by_name ... ok
test tools::arith_derive::inner_addend::tests::an_overwriting_store_is_not_a_stores_at_end_shape ... ok
test tools::arith_derive::inner_addend::tests::an_overwriting_store_replaces_the_limb ... ok
test tools::arith_derive::inner_addend::tests::an_unmodelled_instruction_is_refused_by_name ... ok
test tools::arith_derive::inner_addend::tests::moving_from_the_destination_introduces_rather_than_accumulates ... ok
test tools::arith_derive::inner_addend::tests::no_accumulator_is_refused_by_name ... ok
test tools::arith_derive::inner_addend::tests::the_five_forms_have_distinct_classifications ... ok
test tools::arith_derive::library_fact::tests::the_prologue_fold_fact_records_its_kernel_statement_and_provenance ... ok
test tools::arith_derive::lift::copy_propagation_tests::a_copy_chain_resolves_to_the_original_source ... ok
test tools::arith_derive::lift::copy_propagation_tests::a_copy_resolves_later_reads_through_its_source ... ok
test tools::arith_derive::lift::copy_propagation_tests::a_self_move_or_memory_move_is_not_an_alias ... ok
test tools::arith_derive::lift::copy_propagation_tests::a_write_to_the_copy_destination_breaks_the_alias ... ok
test tools::arith_derive::lift::copy_propagation_tests::copy_propagate_steps_leaves_an_overwritten_destination_alone ... ok
test tools::arith_derive::lift::copy_propagation_tests::copy_propagate_steps_rewrites_a_read_after_a_move ... ok
test tools::arith_derive::linear_certificate::tests::a_budget_stop_is_a_typed_refusal_and_not_an_in_span_none ... ok
test tools::arith_derive::linear_certificate::tests::a_fractional_solution_is_cleared_by_its_denominator ... ok
test tools::arith_derive::linear_certificate::tests::a_carry_atom_witness_is_classified_as_insufficient_carry_representation ... ok
test tools::arith_derive::linear_certificate::tests::a_target_outside_the_span_is_refused ... ok
test tools::arith_derive::linear_certificate::tests::a_scaled_certificate_renders_its_form_and_conclusion ... ok
test tools::arith_derive::linear_certificate::tests::a_product_atom_witness_is_classified_as_a_missing_accumulator_bound ... ok
test tools::arith_derive::linear_certificate::tests::an_out_of_span_target_yields_a_missing_state_relation_witness ... ok
test tools::arith_derive::linear_certificate::tests::an_obstruction_without_semantic_evidence_stays_unclassified ... ok
test tools::arith_derive::linear_certificate::tests::certificate_reproduces_the_target_exactly ... ok
test tools::arith_derive::linear_certificate::tests::coefficient_bounds_are_checked_before_a_multiplication ... ok
test tools::arith_derive::linear_certificate::tests::render_combination_uses_binary_minus_and_numerals ... ok
test tools::arith_derive::linear_certificate::tests::bit_length_counts_the_top_bit ... ok
test tools::arith_derive::linear_certificate::tests::explicit_context_distinguishes_composition_and_nonlinear_categories ... ok
test tools::arith_derive::linear_certificate::tests::the_atom_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::the_coefficient_bit_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::shift_atom_completes_a_target_that_was_out_of_span ... ok
test tools::arith_derive::linear_certificate::tests::the_elimination_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::the_fill_in_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::per_round_identity_of_the_special_form_fold_is_certified ... ok
test tools::arith_derive::linear_certificate::tests::the_required_two_fact_fixture_is_certified ... ok
test tools::arith_derive::linear_certificate::tests::the_row_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::the_shift_fixture_before_the_shift_fact_has_an_exact_witness ... ok
test tools::arith_derive::linear_certificate::tests::zero_is_an_integer ... ok
test tools::arith_derive::literal_word::tests::a_hex_literal_is_normalised ... ok
test tools::arith_derive::literal_word::tests::a_literal_zero_normalises_to_its_residue ... ok
test tools::arith_derive::literal_word::tests::a_mismatched_annotation_is_refused ... ok
test tools::arith_derive::literal_word::tests::a_nonzero_literal_keeps_its_numeral ... ok
test tools::arith_derive::linear_certificate::tests::dropping_the_terminal_carry_atom_drops_out_of_span ... ok
test tools::arith_derive::literal_word::tests::a_variable_word_is_left_alone ... ok
test tools::arith_derive::literal_word::tests::an_unknown_architecture_is_refused_by_name ... ok
test tools::arith_derive::literal_word::tests::an_unsupported_width_is_refused_by_name ... ok
test tools::arith_derive::literal_word::tests::the_architecture_width_is_checked ... ok
test tools::arith_derive::literal_word::tests::the_tactic_pins_the_width ... ok
test tools::arith_derive::montgomery::tests::a_wrong_entry_cancellation_is_refused ... ok
test tools::arith_derive::montgomery::tests::the_combined_accumulator_defines_the_destination_plus_high_carry ... ok
test tools::arith_derive::montgomery::tests::the_combined_pass_is_a_ratio_b_front ... ok
test tools::arith_derive::montgomery::tests::the_first_limb_composes_positionally_with_the_inner_fold ... ok
test tools::arith_derive::montgomery::tests::the_guarded_source_is_zero_on_the_taken_path ... ok
test tools::arith_derive::montgomery::tests::the_inverse_precondition_gives_the_truncated_entry_cancellation ... ok
test tools::arith_derive::montgomery::tests::forcing_exact_truncation_does_not_reproduce_the_absorbed_relation ... ok
test tools::arith_derive::montgomery::tests::the_named_small_radix_cases_replay_symbolically ... ok
test tools::arith_derive::montgomery::tests::the_old_entry_carry_is_refused_without_the_exact_truncation_premise ... ok
test tools::arith_derive::linear_certificate::tests::dropping_the_terminal_carry_atom_yields_an_exact_obstruction_witness ... ok
test tools::arith_derive::montgomery::tests::the_prologue_limb_absorbs_into_the_inner_fold_and_promotes_to_a_certified_derivation ... ok
test tools::arith_derive::montgomery::tests::the_source_term_is_placed_by_the_outer_weighted_sum_not_the_absorbed_pass ... ok
test tools::arith_derive::montgomery::tests::the_transition_check_refuses_a_contribution_over_an_unassigned_quantity ... ok
test tools::arith_derive::linear_certificate::tests::telescoped_recurrence_has_an_integer_certificate ... ok
test tools::arith_derive::montgomery::tests::the_small_radix_grid_is_blind_to_a_radix_polynomial_the_symbolic_layer_refuses ... ok
test tools::arith_derive::montgomery::tests::the_truncated_entry_carry_holds_exhaustively_at_small_radix ... ok
test tools::arith_derive::montgomery::tests::the_transport_telescopes_with_the_general_weighted_recurrence ... ok
test tools::arith_derive::multiflag::tests::a_clobbered_live_chain_is_refused ... ok
test tools::arith_derive::multiflag::tests::adc_writes_cf_and_of ... ok
test tools::arith_derive::multiflag::tests::add_sub_neg_write_of ... ok
test tools::arith_derive::multiflag::tests::adox_add_adox_is_not_one_uninterrupted_of_chain ... ok
test tools::arith_derive::multiflag::tests::memory_operands_keep_structural_identity_in_the_lift ... ok
test tools::arith_derive::multiflag::tests::inc_dec_write_of_and_break_an_of_chain ... ok
test tools::arith_derive::multiflag::tests::nonzeroing_xor_clears_flags_and_updates_destination ... ok
test tools::arith_derive::montgomery::tests::without_prologue_absorption_the_entry_carry_survives_and_is_not_the_absorbed_relation ... ok
test tools::arith_derive::multiflag::tests::one_flag_chain_has_no_of_term ... ok
test tools::arith_derive::multiflag::tests::thirty_two_bit_operands_compose_at_32_bits ... ok
test tools::arith_derive::multiflag::tests::unsupported_instruction_is_refused ... ok
test tools::arith_derive::multiflag::tests::zeroing_xor_defines_destination_zero ... ok
test tools::arith_derive::pass_close::tests::the_closing_is_compiled_in_and_fail_closed ... ok
test tools::arith_derive::pass_close::tests::the_diagnostic_closing_is_the_wrapped_original ... ok
test tools::arith_derive::pass_conservation::tests::a_flag_writing_step_still_breaks_the_shift_chain ... ok
test tools::arith_derive::pass_close::tests::the_splice_replaces_the_final_close_paren ... ok
test tools::arith_derive::multiflag::tests::two_flag_chains_compose_into_one_carry ... ok
test tools::arith_derive::pass_conservation::tests::a_missing_shift_adc_is_a_named_refusal ... ok
test tools::arith_derive::pass_conservation::tests::an_interleaved_copy_does_not_hide_the_two_adc_shifts ... ok
test tools::arith_derive::pass_conservation::tests::the_arm_shape_is_refused_by_the_register_only_gate ... ok
test tools::arith_derive::pass_conservation::tests::the_lemmas_name_no_routine_or_register ... ok
test tools::arith_derive::positional::reindex_tests::an_unsupported_offset_is_refused ... ok
test tools::arith_derive::pass_conservation::tests::the_reference_store_chain_is_derived ... ok
test tools::arith_derive::positional::reindex_tests::the_minus_one_offset_reindexes_the_positional_sum ... ok
test tools::arith_derive::montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target ... ok
test tools::arith_derive::positional::reindex_tests::the_minus_one_offset_shifts_a_bare_counter_index ... ok
test tools::arith_derive::positional::reindex_tests::the_zero_offset_renders_the_bare_counter ... ok
test tools::arith_derive::positional::xcii340_tests::a_lea_and_a_plain_move_are_not_the_two_operand_rewrite ... ok
test tools::arith_derive::positional::xcii340_tests::a_mov_zero_immediate_zeroes_the_entry_words ... ok
test tools::arith_derive::positional::xcii340_tests::a_move_of_a_nonzero_immediate_does_not_satisfy_the_gate ... ok
test tools::arith_derive::positional::xcii340_tests::a_move_of_a_zero_immediate_satisfies_the_gate ... ok
test tools::arith_derive::positional::xcii340_tests::a_self_xor_does_not_satisfy_the_move_immediate_gate ... ok
test tools::arith_derive::positional::xcii340_tests::an_x86_self_xor_zeroes_the_entry_words ... ok
test tools::arith_derive::positional::xcii340_tests::only_the_substituted_zeroing_is_the_xor_only_shape ... ok
test tools::arith_derive::positional::xcii340_tests::reserved_binders_are_not_shadowed ... ok
test tools::arith_derive::positional::xcii340_tests::the_inner_index_relation_accepts_both_orientations ... ok
test tools::arith_derive::positional::xcii340_tests::the_entry_word_registers_resolve_through_the_role_map ... ok
test tools::arith_derive::positional::xcii340_tests::the_self_xor_gate_matches_only_the_self_xor_prologue ... ok
test tools::arith_derive::positional::xcii340_tests::the_two_operand_address_rewrite_is_decoded ... ok
test tools::arith_derive::positional::xcii340_tests::the_x86_diagonal_is_reindexed_to_the_binder_and_not_shifted_again ... ok
test tools::arith_derive::positional::xcii340_tests::the_x86_product_operands_map_to_their_arrays ... ok
test tools::arith_derive::positional::xcii436_tests::a_two_operand_address_build_with_a_move_zeroed_loop_head_derives_the_components ... ok
test tools::arith_derive::positional::xcii436_tests::a_move_zeroed_loop_head_still_derives_the_pointer_components ... ok
test tools::arith_derive::positional::xcii436_tests::an_undecodable_x86_pointer_setup_is_refused ... ok
test tools::arith_derive::positional::xcii436_tests::the_substituted_two_operand_address_build_derives_the_lea_components ... ok
test tools::arith_derive::positional::xcii436_tests::the_x86_pointer_components_are_derived_from_the_decoded_address_modes ... ok
test tools::arith_derive::positional::xcii436_tests::the_x86_pointer_derivation_follows_the_decoded_registers ... ok
test tools::arith_derive::relational_ir::tests::carry_recurrence_lowers_and_round_trips ... ok
test tools::arith_derive::relational_ir::tests::loop_invariant_carries_a_canonical_relation_set ... ok
test tools::arith_derive::relational_ir::tests::malformed_inputs_are_typed_refusals ... ok
test tools::arith_derive::relational_ir::tests::memory_frame_condition_renders_and_refuses_linear_lowering ... ok
test tools::arith_derive::relational_ir::tests::modular_congruence_lowers_and_round_trips ... ok
test tools::arith_derive::relational_ir::tests::product_accumulator_lowers_and_round_trips ... ok
test tools::arith_derive::solve::tests::a_missing_monomial_is_a_certificate ... ok
test tools::arith_derive::relational_ir::tests::weighted_limb_sum_lowers_and_round_trips ... ok
test tools::arith_derive::solve::tests::an_inexact_division_is_unsupported_not_inconsistent ... ok
test tools::arith_derive::solve::tests::zero_budget_is_budget_exhausted ... ok
test tools::arith_derive::solve::tests::the_complete_solver_recovers_the_integer_counterexample ... ok
test tools::arith_derive::tests::a_chain_without_a_carry_is_refused ... ok
test tools::arith_derive::tests::a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness ... ok
test tools::arith_derive::tests::a_polynomial_larger_than_i64_round_trips_through_the_certificate ... ok
test tools::arith_derive::tests::an_adcs_lifts_to_the_add_recurrence ... ok
test tools::arith_derive::tests::an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test tools::arith_derive::tests::b_squared_is_two_to_the_128 ... ok
test tools::arith_derive::tests::conflicting_forms_are_refused ... ok
test tools::arith_derive::tests::the_square_of_two_to_the_thirty_two_is_exact ... ok
test tools::arith_derive::weighted_sum::tests::a_non_unit_index_step_is_refused ... ok
test tools::arith_derive::tests::unestablished_retains_c_0 ... ok
test tools::arith_derive::tests::the_composed_coefficient_b_minus_one_is_exact ... ok
test tools::arith_derive::weighted_sum::tests::a_residual_without_the_weighted_shape_refuses ... ok
test tools::arith_derive::weighted_sum::tests::a_nonzero_initial_index_and_a_non_unit_step_are_kept_apart ... ok
test tools::arith_derive::weighted_sum::tests::a_weighted_sum_separates_prefix_length_from_terminal_extent ... ok
test tools::arith_derive::weighted_sum::tests::a_varying_coefficient_is_refused_until_discharged ... ok
test tools::arith_derive::weighted_sum::tests::competing_weighted_monomials_are_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_accumulator_invariant_has_the_proposed_shape ... ok
test tools::arith_derive::weighted_sum::tests::the_boundary_shape_is_read_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::a_wrongly_claimed_sign_is_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_ghost_telescopes_to_the_weighted_partial_sum ... ok
test tools::arith_derive::weighted_sum::tests::the_factor_tri_state_gates_certified_extraction ... ok
test tools::arith_derive::weighted_sum::tests::the_cancellation_certificate_rejects_a_changed_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_reads_the_coefficient_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::the_potential_sign_is_pinned_by_the_certificate ... ok
test tools::arith_derive::weighted_sum::tests::the_shift_invariant_is_weighted_value_minus_n_q ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_preserves_the_residual_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_coarsening_replays_exactly ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_steps_by_the_weighted_contribution ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_unfolds_to_the_positional_sum ... ok
test tools::arith_derive::weighted_sum::tests::the_refinement_exposes_the_remaining_residual ... ok
test tools::certificate::tests::non_madd_answer_has_only_the_arithmetic_close ... ok
test tools::emit::shape::tests::x86_fixed_width_mod_with_a_stray_arithmetic_step_is_refused ... ok
test tools::postcond::tests::boolean_operand_in_arithmetic_is_rejected ... ok
test tools::postcond::tests::word_arithmetic_with_val_is_word ... ok
test tools::arith_derive::linear_certificate::tests::an_in_span_target_yields_no_obstruction_and_keeps_the_certificate ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_muladd10_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_recognises_the_two_inner_loads_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_two_operand_substitution_object_derives_the_diagonal_if_the_bench_is_present ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::arith_derive::eliminate::tests::the_arm_montredc_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_system_stays_within_default_budgets_at_widths_4_to_9 ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_system_without_the_net_top_rows_has_an_exact_missing_relation_witness ... ok

test result: ok. 382 passed; 0 failed; 0 ignored; 0 measured; 641 filtered out; finished in 2.00s

cap.sh: group=4104975 rc=0 sampled_group_peak_rss_kb=52940 max_process_vmhwm_kb=25584
```

### `tools/cap.sh 12G -- cargo test --offline --test obstruction_witness`

```text
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 3.70s
     Running tests/obstruction_witness.rs (target/debug/deps/obstruction_witness-f825ea506056f4ac)

running 6 tests
test a_b_dependent_coefficient_is_refused_as_outside_the_linear_fragment ... ok
test a_constant_coefficient_relation_converts_to_a_linear_form_exactly ... ok
test a_polynomial_fact_set_is_refused_by_the_bridge_into_the_nonlinear_class ... ok
test a_degree_two_monomial_is_refused_as_outside_the_linear_fragment ... ok
test the_raw_equation_bridge_agrees_on_in_span_and_budget_refusal ... ok
test the_residual_bridge_returns_an_exact_witness_for_an_out_of_span_residual ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=4105464 rc=0 sampled_group_peak_rss_kb=4542880 max_process_vmhwm_kb=1198372
```

### `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`

```text
    Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.38s
cap.sh: group=4106954 rc=0 sampled_group_peak_rss_kb=3929848 max_process_vmhwm_kb=1612672
```

### Census refresh

```text
tools/cap.sh 12G -- cargo build --offline
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 23.48s
cap.sh: group=4108446 rc=0 sampled_group_peak_rss_kb=5085156 max_process_vmhwm_kb=3884060

tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py --tasks-file .bench/xcii636/tasks_census.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
```

Census output summary (verbatim first lines and match-line counts from the captured output):

```text
wrote research/axis-a/current-emission.csv rows=273
compiler_revision 8d1205a2a16cd14238cc4d8ebf670776ed7a8034
emitter_source_sha256 83d31a8ded921485c6a20a81b7bd04989676ca7dfad73fef4820b054bf2bc144
matches=yes lines=227
matches=no lines=46
```

### Dimensions refresh

```text
tools/cap.sh 12G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 273
  changed 0
  emitter_source_sha256 83d31a8ded921485c6a20a81b7bd04989676ca7dfad73fef4820b054bf2bc144
cap.sh: group=4117403 rc=0 sampled_group_peak_rss_kb=31400 max_process_vmhwm_kb=34916
```

### Dashboard

```text
python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (18243 bytes), research/dashboard.json (34738 bytes), updated research/CLAIMS.md metrics block; accepted=273/898 unsupported=625

python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=273/898, unsupported=625; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

### Non-regression (`tools/cap.sh 8G -- python3 .bench/xcii589/nonreg.py`)

```text
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=4117568 rc=0 sampled_group_peak_rss_kb=205300 max_process_vmhwm_kb=190712
```
